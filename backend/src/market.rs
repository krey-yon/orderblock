use crate::analytics::{
    AnalyticsEngine, RankedSnapshot, RankingMode, SnapshotInput, SnapshotPayload, TimeWindow,
    TokenDetailPayload, capture_catalog, capture_swaps, collect_keys,
};
use crate::venues::Market;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{OnceCell, RwLock, RwLockMappedWriteGuard, RwLockReadGuard, RwLockWriteGuard};

#[derive(Clone)]
pub struct MarketState {
    inner: Arc<RwLock<MarketData>>,
}

type SnapshotKey = (Market, TimeWindow, RankingMode);
type SnapshotCell = Arc<OnceCell<Arc<RankedSnapshot>>>;

struct MarketData {
    engine: AnalyticsEngine,
    snapshots: Mutex<(u64, HashMap<SnapshotKey, SnapshotCell>)>,
}

impl MarketState {
    pub fn new(engine: AnalyticsEngine) -> Self {
        let seq = engine.seq;
        Self {
            inner: Arc::new(RwLock::new(MarketData {
                engine,
                snapshots: Mutex::new((seq, HashMap::new())),
            })),
        }
    }

    pub async fn read(&self) -> RwLockReadGuard<'_, AnalyticsEngine> {
        RwLockReadGuard::map(self.inner.read().await, |data| &data.engine)
    }

    pub async fn write(&self) -> RwLockMappedWriteGuard<'_, AnalyticsEngine> {
        let data = self.inner.write().await;
        RwLockWriteGuard::map(data, |data| &mut data.engine)
    }

    pub async fn snapshot(
        &self,
        market: Market,
        window: TimeWindow,
        ranking: RankingMode,
        subscription_id: &str,
        search: Option<&str>,
    ) -> SnapshotPayload {
        let mut payload = self
            .ranked(market, window, ranking)
            .await
            .project(subscription_id, search);
        let (telemetry, completeness) = {
            let data = self.inner.read().await;
            (
                data.engine.telemetry.clone(),
                data.engine.telemetry.coverage_status,
            )
        };
        payload.telemetry = telemetry;
        payload.completeness = completeness;
        payload
    }

    pub async fn token_detail(
        &self,
        market: Market,
        mint: String,
        window: TimeWindow,
    ) -> TokenDetailPayload {
        let ranked = self.ranked(market, window, RankingMode::MostTraded).await;
        let input = self.capture_input(market, window).await;
        tokio::task::spawn_blocking(move || input.token_detail(market, &mint, window, &ranked))
            .await
            .expect("market detail task panicked")
    }

    /// Copy the bounded baseline+window swap slice and the referenced catalog rows out of the
    /// analytics lock. The returned input owns everything the ranking computation needs, so the
    /// expensive scan/classification runs without holding the analytics read lock.
    async fn capture_input(&self, market: Market, window: TimeWindow) -> SnapshotInput {
        let captured = {
            let data = self.inner.read().await;
            capture_swaps(&data.engine, market, window)
        };
        let (pools, mints) = {
            let (pool_keys, mint_keys) = collect_keys(&captured);
            let data = self.inner.read().await;
            capture_catalog(&data.engine, &pool_keys, &mint_keys)
        };
        SnapshotInput::from_captured(captured, pools, mints)
    }

    async fn ranked(
        &self,
        market: Market,
        window: TimeWindow,
        ranking: RankingMode,
    ) -> Arc<RankedSnapshot> {
        // One build per window and ranking for this market state. Searches share the
        // same ranked rows, so client-supplied terms cannot grow the cache.
        let cell = {
            let data = self.inner.read().await;
            let mut cache = data.snapshots.lock().unwrap();
            if cache.0 != data.engine.seq {
                cache.1.clear();
                cache.0 = data.engine.seq;
            }
            cache
                .1
                .entry((market, window, ranking))
                .or_default()
                .clone()
        };

        let state = self.clone();
        cell.get_or_init(move || async move {
            let input = state.capture_input(market, window).await;
            tokio::task::spawn_blocking(move || {
                Arc::new(input.rank_snapshot(market, window, ranking))
            })
            .await
            .expect("market snapshot task panicked")
        })
        .await
        .clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn preserves_snapshot_cache_across_telemetry_only_writes() {
        let state = MarketState::new(AnalyticsEngine::new(5000.0, 2, 900, 1800));
        let first = state
            .snapshot(
                Market::All,
                TimeWindow::M5,
                RankingMode::Gainers,
                "s1",
                None,
            )
            .await;

        {
            let mut guard = state.write().await;
            guard.telemetry.ws_connected = true;
        }
        {
            let data = state.inner.read().await;
            let cache = data.snapshots.lock().unwrap();
            assert_eq!(cache.1.len(), 1);
            assert_eq!(cache.0, first.seq);
        }

        {
            let mut guard = state.write().await;
            guard.seq += 1;
        }
        let second = state
            .snapshot(
                Market::All,
                TimeWindow::M5,
                RankingMode::Gainers,
                "s1",
                None,
            )
            .await;
        assert_eq!(second.seq, first.seq + 1);
    }
}
