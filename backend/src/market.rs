use crate::analytics::{
    AnalyticsEngine, RankedSnapshot, RankingMode, SnapshotInput, SnapshotPayload, TimeWindow,
    TokenDetailPayload, capture_catalog, capture_swaps, collect_keys,
};
use crate::venues::Market;
use futures_util::FutureExt;
use std::collections::{HashMap, HashSet};
use std::panic::AssertUnwindSafe;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use tokio::sync::{OnceCell, RwLock, RwLockMappedWriteGuard, RwLockReadGuard, RwLockWriteGuard};
use tracing::warn;

const SNAPSHOT_REFRESH_MIN_INTERVAL: Duration = Duration::from_secs(1);
const SNAPSHOT_MAX_STALE: Duration = Duration::from_secs(120);

#[derive(Clone)]
pub struct MarketState {
    inner: Arc<RwLock<MarketData>>,
}

type SnapshotKey = (Market, TimeWindow, RankingMode);
type SnapshotCell = Arc<OnceCell<Arc<RankedSnapshot>>>;

struct CachedSnapshot {
    at: Instant,
    snapshot: Arc<RankedSnapshot>,
}

struct SnapshotCache {
    seq: u64,
    cells: HashMap<SnapshotKey, SnapshotCell>,
    stale: HashMap<SnapshotKey, CachedSnapshot>,
    refreshing: HashSet<SnapshotKey>,
}

struct MarketData {
    engine: AnalyticsEngine,
    snapshots: Mutex<SnapshotCache>,
}

impl MarketState {
    pub fn new(engine: AnalyticsEngine) -> Self {
        let seq = engine.seq;
        Self {
            inner: Arc::new(RwLock::new(MarketData {
                engine,
                snapshots: Mutex::new(SnapshotCache {
                    seq,
                    cells: HashMap::new(),
                    stale: HashMap::new(),
                    refreshing: HashSet::new(),
                }),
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

    async fn compute_ranked(&self, key: SnapshotKey) -> Arc<RankedSnapshot> {
        let (market, window, ranking) = key;
        let cell = {
            let data = self.inner.read().await;
            let mut cache = data.snapshots.lock().unwrap();
            if cache.seq != data.engine.seq {
                cache.cells.clear();
                cache.seq = data.engine.seq;
            }
            cache.cells.entry(key).or_default().clone()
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

    async fn store_snapshot(&self, key: SnapshotKey, snapshot: Arc<RankedSnapshot>) {
        let data = self.inner.read().await;
        let mut cache = data.snapshots.lock().unwrap();
        cache.stale.insert(
            key,
            CachedSnapshot {
                at: Instant::now(),
                snapshot,
            },
        );
        cache.refreshing.remove(&key);
    }

    async fn clear_refreshing(&self, key: SnapshotKey) {
        let data = self.inner.read().await;
        let mut cache = data.snapshots.lock().unwrap();
        cache.refreshing.remove(&key);
    }

    fn spawn_refresh(&self, key: SnapshotKey) {
        let state = self.clone();
        tokio::spawn(async move {
            match AssertUnwindSafe(state.compute_ranked(key))
                .catch_unwind()
                .await
            {
                Ok(snapshot) => state.store_snapshot(key, snapshot).await,
                Err(_) => {
                    warn!("market snapshot refresh panicked; clearing in-flight marker");
                    state.clear_refreshing(key).await;
                }
            }
        });
    }

    async fn ranked(
        &self,
        market: Market,
        window: TimeWindow,
        ranking: RankingMode,
    ) -> Arc<RankedSnapshot> {
        let key = (market, window, ranking);
        enum Action {
            Cached(Arc<RankedSnapshot>, bool),
            StartRefresh,
            Wait,
        }

        loop {
            let action = {
                let data = self.inner.read().await;
                let mut cache = data.snapshots.lock().unwrap();
                if cache.seq != data.engine.seq {
                    cache.cells.clear();
                    cache.seq = data.engine.seq;
                }
                if let Some(cell) = cache.cells.get(&key)
                    && let Some(snapshot) = cell.get()
                {
                    Action::Cached(snapshot.clone(), false)
                } else if let Some((age, snapshot)) = cache
                    .stale
                    .get(&key)
                    .map(|entry| (entry.at.elapsed(), entry.snapshot.clone()))
                {
                    if age <= SNAPSHOT_MAX_STALE {
                        let should_refresh = !cache.refreshing.contains(&key)
                            && age >= SNAPSHOT_REFRESH_MIN_INTERVAL;
                        if should_refresh {
                            cache.refreshing.insert(key);
                        }
                        Action::Cached(snapshot, should_refresh)
                    } else if cache.refreshing.contains(&key) {
                        Action::Wait
                    } else {
                        cache.refreshing.insert(key);
                        Action::StartRefresh
                    }
                } else if cache.refreshing.contains(&key) {
                    Action::Wait
                } else {
                    cache.refreshing.insert(key);
                    Action::StartRefresh
                }
            };

            match action {
                Action::Cached(snapshot, refresh) => {
                    if refresh {
                        self.spawn_refresh(key);
                    }
                    return snapshot;
                }
                Action::Wait => {
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
                Action::StartRefresh => {
                    self.spawn_refresh(key);
                    tokio::time::sleep(Duration::from_millis(25)).await;
                }
            }
        }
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
            assert!(
                cache
                    .stale
                    .contains_key(&(Market::All, TimeWindow::M5, RankingMode::Gainers))
            );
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
        assert_eq!(first.seq, second.seq);
        tokio::time::sleep(Duration::from_millis(80)).await;
        let third = state
            .snapshot(
                Market::All,
                TimeWindow::M5,
                RankingMode::Gainers,
                "s1",
                None,
            )
            .await;
        assert!(third.seq >= second.seq);
    }
}
