use crate::analytics::{
    AnalyticsEngine, RankedSnapshot, RankingMode, SnapshotPayload, TimeWindow, TokenDetailPayload,
};
use crate::venues::Market;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use tokio::sync::{
    OnceCell, OwnedRwLockReadGuard, RwLock, RwLockMappedWriteGuard, RwLockReadGuard,
    RwLockWriteGuard,
};

#[derive(Clone)]
pub struct MarketState {
    inner: Arc<RwLock<MarketData>>,
}

type SnapshotKey = (Market, TimeWindow, RankingMode);
type SnapshotCell = Arc<OnceCell<Arc<RankedSnapshot>>>;

struct MarketData {
    engine: AnalyticsEngine,
    snapshots: Mutex<HashMap<SnapshotKey, SnapshotCell>>,
}

impl MarketState {
    pub fn new(engine: AnalyticsEngine) -> Self {
        Self {
            inner: Arc::new(RwLock::new(MarketData {
                engine,
                snapshots: Mutex::new(HashMap::new()),
            })),
        }
    }

    pub async fn read(&self) -> RwLockReadGuard<'_, AnalyticsEngine> {
        RwLockReadGuard::map(self.inner.read().await, |data| &data.engine)
    }

    pub async fn write(&self) -> RwLockMappedWriteGuard<'_, AnalyticsEngine> {
        let mut data = self.inner.write().await;
        data.snapshots.get_mut().unwrap().clear();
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
        let data = Arc::new(self.inner.clone().read_owned().await);
        Self::ranked(data, market, window, ranking)
            .await
            .project(subscription_id, search)
    }

    pub async fn token_detail(
        &self,
        market: Market,
        mint: String,
        window: TimeWindow,
    ) -> TokenDetailPayload {
        let data = Arc::new(self.inner.clone().read_owned().await);
        let ranked = Self::ranked(data.clone(), market, window, RankingMode::MostTraded).await;
        tokio::task::spawn_blocking(move || {
            data.engine.token_detail(market, &mint, window, &ranked)
        })
        .await
        .expect("market detail task panicked")
    }

    async fn ranked(
        data: Arc<OwnedRwLockReadGuard<MarketData>>,
        market: Market,
        window: TimeWindow,
        ranking: RankingMode,
    ) -> Arc<RankedSnapshot> {
        // One build per window and ranking for this market state. Searches share the
        // same ranked rows, so client-supplied terms cannot grow the cache.
        let entry = data
            .snapshots
            .lock()
            .unwrap()
            .entry((market, window, ranking))
            .or_default()
            .clone();

        entry
            .get_or_init(move || async move {
                tokio::task::spawn_blocking(move || {
                    Arc::new(data.engine.rank_snapshot(market, window, ranking))
                })
                .await
                .expect("market snapshot task panicked")
            })
            .await
            .clone()
    }
}
