use crate::analytics::{AnalyticsEngine, CompletenessStatus};
use crate::config::AppConfig;
use crate::db::{
    count_pending_signatures, count_unknown_variants, load_all_mints, load_all_pools,
    load_checkpoint, load_swaps_since,
};
use crate::ingest::SolanaRpcClient;
use crate::market::MarketState;
use crate::pricing::PricingEngine;
use crate::venues::market_checkpoint_id;
use sqlx::SqlitePool;
use std::time::Instant;
use tokio::sync::broadcast;

#[derive(Clone)]
pub struct AppState {
    pub config: AppConfig,
    pub rpc: SolanaRpcClient,
    pub db: SqlitePool,
    pub analytics: MarketState,
    pub pricing: PricingEngine,
    pub notify_tx: broadcast::Sender<()>,
    pub started_at: Instant,
}

impl AppState {
    pub async fn initialize(config: AppConfig, db: SqlitePool) -> Result<Self, sqlx::Error> {
        let rpc = SolanaRpcClient::new_pool_with_limits(
            config.solana_http_urls.clone(),
            config.rpc_max_concurrency,
            config.rpc_min_interval_ms,
            config.rpc_global_max_rps,
            config.rpc_daily_credit_budget,
        )
        .with_commitment(config.solana_commitment);
        let pricing = PricingEngine::new(&config);
        let analytics = MarketState::new(AnalyticsEngine::new(
            config.min_liquidity_usd,
            config.min_swaps_window,
            config.quote_freshness_secs,
            config.baseline_freshness_secs,
        ));

        let now_secs = chrono::Utc::now().timestamp();
        let warm_since = now_secs - (21_600 + config.baseline_freshness_secs + 3600);
        pricing.warm_from_db(&db, warm_since).await?;

        let pools = load_all_pools(&db).await?;
        let mints = load_all_mints(&db).await?;
        let swaps = load_swaps_since(&db, warm_since).await?;
        let scope = market_checkpoint_id(&config.solana_cluster);
        let mut checkpoint = if config.enable_ingest {
            crate::ingest::restore_coverage(&db, &scope, &config, now_secs).await?
        } else {
            load_checkpoint(&db, &scope).await?
        };
        if checkpoint.is_none() && !config.enable_ingest {
            checkpoint = load_checkpoint(&db, &config.solana_cluster).await?;
        }
        let pending_count = count_pending_signatures(&db).await.unwrap_or(0);
        let unknown_count = count_unknown_variants(&db).await.unwrap_or(0);

        {
            let mut guard = analytics.write().await;
            for p in pools {
                guard.pools.insert(p.pool_pubkey.clone(), p);
            }
            for m in mints {
                guard.mints.insert(m.mint_pubkey.clone(), m);
            }
            let cluster_swaps: Vec<_> = swaps
                .into_iter()
                .filter(|swap| swap.cluster == config.solana_cluster)
                .collect();
            guard.insert_swaps_batch(cluster_swaps, false);
            if let Some(cp) = checkpoint {
                guard.telemetry.last_covered_slot = cp.last_covered_slot;
                guard.telemetry.last_covered_block_time = cp.last_covered_block_time;
                guard.telemetry.coverage_start_time = cp.coverage_start_time;
                guard.telemetry.backfill_complete = cp.backfill_complete;
            }
            guard.telemetry.pending_count = pending_count;
            guard.telemetry.unknown_variants_count = unknown_count;
            guard.telemetry.pools_known = guard.pools.len();
            guard.telemetry.mints_known = guard.mints.len();
            guard.telemetry.coverage_status = if guard.swaps.is_empty() {
                CompletenessStatus::Synchronizing
            } else if guard.telemetry.backfill_complete && pending_count == 0 {
                CompletenessStatus::Current
            } else {
                CompletenessStatus::Partial
            };
        }

        let (notify_tx, _) = broadcast::channel(256);

        Ok(Self {
            config,
            rpc,
            db,
            analytics,
            pricing,
            notify_tx,
            started_at: Instant::now(),
        })
    }
}
