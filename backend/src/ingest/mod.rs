mod coverage;

use crate::analytics::CompletenessStatus;
use crate::config::AppConfig;
use crate::db::{
    IngestCheckpoint, MarketBlock, MintRow, PoolRow, SwapRow, commit_block_swaps, count_pending_signatures,
    count_unknown_variants, load_checkpoint, load_market_blocks, save_checkpoint, upsert_catalog_pool,
    upsert_mint_decimals, upsert_pool, upsert_pools_batch,
};
use crate::decoder::damm_v1::{DAMM_V1_PROGRAM_ID, decode_damm_v1_pool_account};
use crate::decoder::damm_v2::{DAMM_V2_PROGRAM_ID, decode_damm_v2_pool_account};
use crate::decoder::dbc::{DBC_PROGRAM_ID, decode_dbc_virtual_pool_account};
use crate::decoder::dlmm::{
    DLMM_PROGRAM_ID, DecodedSwapEvent, LB_PAIR_DISCRIMINATOR, RpcBlockResult, RpcTransaction,
    SPL_TOKEN_PROGRAM_ID, TOKEN_2022_PROGRAM_ID, UnknownVariantRecord,
    block_tx_mentions_trading_program, decode_lb_pair_account, decode_mint_decimals,
};
use crate::decoder::dlmm_pro::{DLMM_PRO_PROGRAM_ID, decode_dlmm_pro_pool_account};
use crate::decoder::decode_trade_transaction;
use crate::venues::{TRADING_PROGRAMS, market_checkpoint_id};
use crate::market::MarketState;
use crate::pricing::{PricingEngine, SwapPricingInput};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, Notify, Semaphore, broadcast, mpsc};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::{debug, info, warn};

#[derive(Debug)]
struct DiscoveredSlot {
    slot: u64,
    discovered_at: Instant,
}

#[derive(Debug)]
struct FetchedBlock {
    live: bool,
    slot: u64,
    discovered_at: Instant,
    block: RpcBlockResult,
}

#[derive(Debug)]
struct DecodedBlockBatch {
    live: bool,
    block: MarketBlock,
    discovered_at: Instant,
    swaps: Vec<(usize, DecodedSwapEvent)>,
    unknown_variants: Vec<UnknownVariantRecord>,
    mint_decimal_hints: HashMap<String, u8>,
}

#[derive(Debug)]
struct ReadyBlockCommit {
    live: bool,
    block: MarketBlock,
    discovered_at: Instant,
    swaps: Vec<SwapRow>,
    unknown_variants: Vec<UnknownVariantRecord>,
}

#[derive(Clone)]
pub struct SolanaRpcClient {
    http: reqwest::Client,
    url: String,
    semaphore: Arc<Semaphore>,
    min_interval: Duration,
    last_req_at: Arc<Mutex<Instant>>,
    pub throttle_count: Arc<AtomicU64>,
}

impl SolanaRpcClient {
    pub fn new(url: String, max_concurrency: usize, min_interval_ms: u64) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .expect("solana reqwest client");
        Self {
            http,
            url,
            semaphore: Arc::new(Semaphore::new(max_concurrency)),
            min_interval: Duration::from_millis(min_interval_ms),
            last_req_at: Arc::new(Mutex::new(
                Instant::now() - Duration::from_millis(min_interval_ms),
            )),
            throttle_count: Arc::new(AtomicU64::new(0)),
        }
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let _permit = self
            .semaphore
            .acquire()
            .await
            .map_err(|_| "rpc semaphore closed".to_string())?;

        if !self.min_interval.is_zero() {
            let mut last = self.last_req_at.lock().await;
            let now = Instant::now();
            if *last > now {
                let wait = *last - now;
                drop(last);
                tokio::time::sleep(wait).await;
                let mut last2 = self.last_req_at.lock().await;
                *last2 = Instant::now() + self.min_interval;
            } else {
                let elapsed = now.duration_since(*last);
                if elapsed < self.min_interval {
                    tokio::time::sleep(self.min_interval - elapsed).await;
                }
                *last = Instant::now();
            }
        }

        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params
        });

        let resp = self
            .http
            .post(&self.url)
            .json(&body)
            .send()
            .await
            .map_err(|e| format!("http error: {e}"))?;

        if resp.status() == reqwest::StatusCode::TOO_MANY_REQUESTS {
            self.throttle_count.fetch_add(1, Ordering::Relaxed);
            let mut last = self.last_req_at.lock().await;
            *last = Instant::now() + Duration::from_millis(1200);
            return Err("rpc_throttled_429".to_string());
        }

        let status = resp.status();
        let val: Value = resp
            .json()
            .await
            .map_err(|e| format!("json parse error ({status}): {e}"))?;

        if let Some(err) = val.get("error") {
            let code = err.get("code").and_then(|c| c.as_i64()).unwrap_or_default();
            let msg = err
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("unknown rpc error");
            if code == -32429 || code == 429 || msg.contains("Too many") {
                self.throttle_count.fetch_add(1, Ordering::Relaxed);
                let mut last = self.last_req_at.lock().await;
                *last = Instant::now() + Duration::from_millis(1200);
                return Err(format!("rpc_throttled: {msg}"));
            }
            return Err(format!("rpc_error({code}): {msg}"));
        }

        Ok(val.get("result").cloned().unwrap_or(Value::Null))
    }

    pub async fn get_slot(&self) -> Result<u64, String> {
        let res = self
            .call("getSlot", json!([{ "commitment": "finalized" }]))
            .await?;
        res.as_u64().ok_or_else(|| "invalid getSlot result".to_string())
    }

    pub async fn get_blocks(&self, start_slot: u64, end_slot: u64) -> Result<Vec<u64>, String> {
        let res = self
            .call(
                "getBlocks",
                json!([start_slot, end_slot, { "commitment": "finalized" }]),
            )
            .await?;
        serde_json::from_value(res).map_err(|e| format!("getBlocks parse error: {e}"))
    }

    pub async fn get_block(&self, slot: u64) -> Result<Option<RpcBlockResult>, String> {
        let res = self
            .call(
                "getBlock",
                json!([
                    slot,
                    {
                        "encoding": "json",
                        "maxSupportedTransactionVersion": 1,
                        "transactionDetails": "full",
                        "rewards": false,
                        "commitment": "finalized"
                    }
                ]),
            )
            .await?;
        if res.is_null() {
            return Ok(None);
        }
        let parsed: RpcBlockResult =
            serde_json::from_value(res).map_err(|e| format!("getBlock deserialize error: {e}"))?;
        Ok(Some(parsed))
    }

    pub async fn get_account_base64(&self, pubkey: &str) -> Result<Option<(Vec<u8>, String)>, String> {
        let res = self
            .call(
                "getAccountInfo",
                json!([pubkey, {"encoding": "base64", "commitment": "finalized"}]),
            )
            .await?;
        res.get("value")
            .filter(|value| !value.is_null())
            .map(decode_account_base64)
            .transpose()
    }

    async fn get_multiple_accounts_base64(
        &self,
        pubkeys: &[&str],
    ) -> Result<HashMap<String, (Vec<u8>, String)>, String> {
        let res = self
            .call(
                "getMultipleAccounts",
                json!([pubkeys, {"encoding": "base64", "commitment": "finalized"}]),
            )
            .await?;
        let values = res
            .get("value")
            .and_then(Value::as_array)
            .filter(|values| values.len() == pubkeys.len())
            .ok_or_else(|| "getMultipleAccounts returned an unexpected number of accounts".to_string())?;
        Ok(pubkeys
            .iter()
            .zip(values)
            .filter_map(|(pubkey, value)| {
                Some(((*pubkey).to_owned(), decode_account_base64(value).ok()?))
            })
            .collect())
    }
}

fn decode_account_base64(value: &Value) -> Result<(Vec<u8>, String), String> {
    let encoded = value
        .get("data")
        .and_then(|data| data.get(0))
        .and_then(Value::as_str)
        .ok_or_else(|| "missing account base64".to_string())?;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .map_err(|error| format!("base64 decode error: {error}"))?;
    let owner = value
        .get("owner")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Ok((bytes, owner))
}

pub fn spawn_ingest_pipeline(
    config: AppConfig,
    db: SqlitePool,
    analytics: MarketState,
    pricing: PricingEngine,
    notify_tx: broadcast::Sender<()>,
) {
    if !config.enable_ingest {
        info!("ingest disabled via ENABLE_INGEST=false");
        return;
    }

    let rpc = SolanaRpcClient::new(
        config.solana_http_url.clone(),
        config.rpc_max_concurrency,
        config.rpc_min_interval_ms,
    );

    let (live_slot_tx, live_slot_rx) = mpsc::channel::<DiscoveredSlot>(64);
    let (backfill_slot_tx, backfill_slot_rx) = mpsc::channel::<DiscoveredSlot>(64);
    let (fetch_tx, fetch_rx) = mpsc::channel::<FetchedBlock>(32);
    let (decode_tx, decode_rx) = mpsc::channel::<DecodedBlockBatch>(32);
    let (db_tx, db_rx) = mpsc::channel::<ReadyBlockCommit>(32);
    let live_wake = Arc::new(Notify::new());

    // Clear stale per-signature pending backlog if switching to block stream.
    {
        let db_clean = db.clone();
        tokio::spawn(async move {
            let _ = sqlx::query("DELETE FROM pending_signatures WHERE source IN ('ws_logs', 'backfill', 'reconnect_overlap')")
                .execute(&db_clean)
                .await;
        });
    }

    // 0. Periodic CoinGecko base quote refresh (SOL/USDC/USDT 24h 5m history).
    {
        let pricing_bg = pricing.clone();
        let db_bg = db.clone();
        tokio::spawn(async move {
            pricing_bg.refresh_base_quotes(&db_bg).await;
            let mut ticker = tokio::time::interval(Duration::from_secs(60));
            loop {
                ticker.tick().await;
                pricing_bg.refresh_base_quotes(&db_bg).await;
            }
        });
    }

    // 0b. Periodic CoinGecko Pro Meteora DLMM + DAMM v2 DEX catalog & verified category sync.
    {
        let pricing_cat = pricing.clone();
        let db_cat = db.clone();
        let analytics_cat = analytics.clone();
        let notify_cat = notify_tx.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(300));
            loop {
                ticker.tick().await;
                let (pools, mints) = pricing_cat.sync_meteora_dex_catalog(&db_cat).await;
                if !pools.is_empty() || !mints.is_empty() {
                    let mut guard = analytics_cat.write().await;
                    for p in pools {
                        guard.pools.insert(p.pool_pubkey.clone(), p);
                    }
                    for m in mints {
                        guard
                            .mints
                            .entry(m.mint_pubkey.clone())
                            .and_modify(|existing| {
                                if m.symbol.is_some() {
                                    existing.symbol = m.symbol.clone();
                                }
                                if m.name.is_some() {
                                    existing.name = m.name.clone();
                                }
                                if m.category.is_some() {
                                    existing.category = m.category.clone();
                                }
                                if m.image_url.is_some() {
                                    existing.image_url = m.image_url.clone();
                                }
                                if m.coingecko_id.is_some() {
                                    existing.coingecko_id = m.coingecko_id.clone();
                                }
                                if m.spot_price_usd.is_some() {
                                    existing.spot_price_usd = m.spot_price_usd;
                                }
                                if m.liquidity_usd.is_some() {
                                    existing.liquidity_usd = m.liquidity_usd;
                                }
                                existing.metadata_updated_at = m.metadata_updated_at;
                            })
                            .or_insert(m);
                    }
                    guard.telemetry.pools_known = guard.pools.len();
                    guard.telemetry.mints_known = guard.mints.len();
                    guard.seq += 1;
                    drop(guard);
                    let _ = notify_cat.send(());
                }
            }
        });
    }

    {
        let pricing = pricing.clone();
        let db = db.clone();
        let analytics = analytics.clone();
        let notify = notify_tx.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(300));
            ticker.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            loop {
                ticker.tick().await;
                let pools = pricing.sync_orca_catalog(&db).await;
                if pools.is_empty() {
                    continue;
                }
                let mut guard = analytics.write().await;
                for pool in pools {
                    guard.pools.insert(pool.pool_pubkey.clone(), pool);
                }
                guard.telemetry.pools_known = guard.pools.len();
                guard.seq += 1;
                drop(guard);
                let _ = notify.send(());
            }
        });
    }

    // 1. Optional program-owned LbPair discriminator seed (fast warm skip if >= 10,000 pools already in DB).
    if !config.skip_seed_program_accounts {
        let rpc_seed = rpc.clone();
        let db_seed = db.clone();
        let analytics_seed = analytics.clone();
        tokio::spawn(async move {
            tokio::join!(
                seed_dlmm_pools(&rpc_seed, &db_seed, &analytics_seed),
                seed_whirlpool_pools(&rpc_seed, &db_seed, &analytics_seed),
            );
        });
    }

    // 2. Live WebSocket `logsSubscribe` listener for connectivity status + instant live slot wakeups.
    {
        let config_ws = config.clone();
        let analytics_ws = analytics.clone();
        let wake_ws = live_wake.clone();
        tokio::spawn(async move {
            run_logs_subscribe_loop(config_ws, analytics_ws, wake_ws).await;
        });
    }

    // 3. Finalized slot discovery (live head poller + historical backfill walker).
    {
        let config_disc = config.clone();
        let rpc_disc = rpc.clone();
        let db_disc = db.clone();
        let analytics_disc = analytics.clone();
        tokio::spawn(async move {
            run_slot_discovery(
                config_disc,
                rpc_disc,
                db_disc,
                analytics_disc,
                live_slot_tx,
                backfill_slot_tx,
                live_wake,
            )
            .await;
        });
    }

    // 4. Block fetch stage (live finalized head prioritized over historical backfill).
    {
        let rpc_fetch = rpc.clone();
        let analytics_fetch = analytics.clone();
        let max_workers = config.rpc_max_concurrency.max(1);
        tokio::spawn(async move {
            run_block_fetch_stage(
                live_slot_rx,
                backfill_slot_rx,
                fetch_tx,
                rpc_fetch,
                analytics_fetch,
                max_workers,
            )
            .await;
        });
    }

    // 5. Normalize all supported market executions.
    {
        tokio::spawn(async move {
            run_block_decode_stage(fetch_rx, decode_tx).await;
        });
    }

    // 6. Pool/Mint metadata batch enrichment & historical quote pricing stage.
    {
        let rpc_enrich = rpc.clone();
        let db_enrich = db.clone();
        let analytics_enrich = analytics.clone();
        let pricing_enrich = pricing.clone();
        let cluster = config.solana_cluster.clone();
        tokio::spawn(async move {
            run_block_enrich_and_price_stage(
                decode_rx,
                db_tx,
                rpc_enrich,
                db_enrich,
                analytics_enrich,
                pricing_enrich,
                cluster,
            )
            .await;
        });
    }

    // 7. Atomic block DB writer + checkpoint + WebSocket notify.
    {
        let db_writer = db;
        let analytics_writer = analytics;
        let scope = market_checkpoint_id(&config.solana_cluster);
        let coverage_secs = coverage_window_secs(&config);
        tokio::spawn(async move {
            run_block_db_writer_stage(
                db_rx, db_writer, analytics_writer, rpc, notify_tx, scope, coverage_secs,
            )
            .await;
        });
    }
}

async fn seed_dlmm_pools(rpc: &SolanaRpcClient, db: &SqlitePool, analytics: &MarketState) {
    {
        let guard = analytics.read().await;
        if guard.pools.len() >= 10_000 {
            info!(pools = guard.pools.len(), "using warm SQLite DLMM pool registry");
            return;
        }
    }
    let disc_b58 = bs58::encode(LB_PAIR_DISCRIMINATOR).into_string();
    let res = rpc
        .call(
            "getProgramAccounts",
            json!([
                DLMM_PROGRAM_ID,
                {
                    "encoding": "base64",
                    "commitment": "finalized",
                    "dataSlice": { "offset": 0, "length": 216 },
                    "filters": [{ "memcmp": { "offset": 0, "bytes": disc_b58 } }]
                }
            ]),
        )
        .await;

    match res {
        Ok(Value::Array(items)) => {
            let now_secs = chrono::Utc::now().timestamp();
            let mut batch_rows = Vec::with_capacity(items.len());
            for item in items {
                let Some(pubkey) = item.get("pubkey").and_then(|p| p.as_str()) else {
                    continue;
                };
                let Some(data_b64) = item
                    .get("account")
                    .and_then(|a| a.get("data"))
                    .and_then(|d| d.get(0))
                    .and_then(|s| s.as_str())
                else {
                    continue;
                };
                let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data_b64) else {
                    continue;
                };
                if let Ok(decoded) = decode_lb_pair_account(&bytes) {
                    batch_rows.push((pubkey.to_string(), decoded));
                }
            }

            let seeded = batch_rows.len();
            for chunk in batch_rows.chunks(2500) {
                if let Err(err) = upsert_pools_batch(db, chunk, "dlmm", "gpa_seed", now_secs).await {
                    warn!(error = %err, "chunked pool seed DB write failed");
                }
            }

            {
                let mut guard = analytics.write().await;
                for (pubkey, decoded) in batch_rows {
                    guard.pools.insert(
                        pubkey.clone(),
                        PoolRow {
                            pool_pubkey: pubkey,
                            venue: "dlmm".to_string(),
                            token_x_mint: decoded.token_x_mint,
                            token_y_mint: decoded.token_y_mint,
                            reserve_x: decoded.reserve_x,
                            reserve_y: decoded.reserve_y,
                            bin_step: i64::from(decoded.bin_step),
                            active_id: i64::from(decoded.active_id),
                            pair_type: i64::from(decoded.pair_type),
                            token_x_program_flag: i64::from(decoded.token_x_program_flag),
                            token_y_program_flag: i64::from(decoded.token_y_program_flag),
                            liquidity_usd: None,
                            source: "gpa_seed".to_string(),
                            updated_at: now_secs,
                        },
                    );
                }
                guard.telemetry.pools_known = guard.pools.len();
            }
            info!(seeded, "seeded DLMM pool registry from getProgramAccounts");
        }
        Ok(_) => {}
        Err(err) => {
            warn!(error = %err, "getProgramAccounts seed skipped (will resolve unknown pools on demand)");
        }
    }
}

async fn seed_whirlpool_pools(rpc: &SolanaRpcClient, db: &SqlitePool, analytics: &MarketState) {
    use crate::decoder::orca::{WHIRLPOOL_ACCOUNT_DISCRIMINATOR, decode_pool};
    use crate::venues::{WHIRLPOOL, WHIRLPOOL_IMMUTABLE};

    let discriminator = bs58::encode(WHIRLPOOL_ACCOUNT_DISCRIMINATOR).into_string();
    for owner in [WHIRLPOOL, WHIRLPOOL_IMMUTABLE] {
        let res = rpc.call("getProgramAccounts", json!([owner, {
            "commitment": "finalized",
            "encoding": "base64",
            "dataSlice": {"offset": 0, "length": 245},
            "filters": [{"memcmp": {"offset": 0, "bytes": discriminator}}]
        }])).await;
        let value = match res {
            Ok(value) => value,
            Err(error) => {
                debug!(program = owner, %error, "Whirlpool pool discovery will use swaps and the catalog");
                continue;
            }
        };
        let Some(accounts) = value.as_array() else { continue };
        let now = chrono::Utc::now().timestamp();
        let mut rows = Vec::with_capacity(accounts.len());
        for account in accounts {
            let Some(address) = account["pubkey"].as_str() else { continue };
            let Some(encoded) = account["account"]["data"][0].as_str() else { continue };
            let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) else { continue };
            let Some((_, pool)) = decode_pool(owner, &bytes) else { continue };
            rows.push((address.to_owned(), pool));
        }
        let venue = crate::venues::trading_program(owner).unwrap().id;
        for chunk in rows.chunks(1000) {
            if let Err(error) = upsert_pools_batch(db, chunk, venue, "program_scan", now).await {
                warn!(program = owner, %error, "could not store seed pools");
                break;
            }
            let mut guard = analytics.write().await;
            for (address, pool) in chunk {
                guard.pools.entry(address.clone()).or_insert_with(|| PoolRow {
                    pool_pubkey: address.clone(),
                    venue: venue.into(),
                    token_x_mint: pool.token_x_mint.clone(),
                    token_y_mint: pool.token_y_mint.clone(),
                    reserve_x: pool.reserve_x.clone(),
                    reserve_y: pool.reserve_y.clone(),
                    bin_step: 0,
                    active_id: 0,
                    pair_type: 0,
                    token_x_program_flag: 0,
                    token_y_program_flag: 0,
                    liquidity_usd: None,
                    source: "program_scan".into(),
                    updated_at: now,
                });
            }
            guard.telemetry.pools_known = guard.pools.len();
        }
    }
}

async fn run_logs_subscribe_loop(
    config: AppConfig,
    analytics: MarketState,
    live_wake: Arc<Notify>,
) {
    let mut attempt = 0u32;
    loop {
        match tokio_tungstenite::connect_async(&config.solana_ws_url).await {
            Ok((ws_stream, _)) => {
                attempt = 0;
                info!("connected to Solana WebSocket logsSubscribe");
                let (mut write, mut read) = ws_stream.split();

                for (idx, program) in TRADING_PROGRAMS.iter().enumerate() {
                    let prog_id = program.program_id;
                    let sub_msg = json!({
                        "jsonrpc": "2.0",
                        "id": idx + 1,
                        "method": "logsSubscribe",
                        "params": [
                            { "mentions": [prog_id] },
                            { "commitment": "finalized" }
                        ]
                    });
                    if write
                        .send(WsMessage::Text(sub_msg.to_string().into()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }

                {
                    let mut guard = analytics.write().await;
                    guard.telemetry.ws_connected = true;
                }

                let mut ping_interval = tokio::time::interval(Duration::from_secs(20));
                loop {
                    tokio::select! {
                        _ = ping_interval.tick() => {
                            if write.send(WsMessage::Ping(Vec::new().into())).await.is_err() {
                                break;
                            }
                        }
                        msg = read.next() => {
                            let Some(Ok(frame)) = msg else {
                                break;
                            };
                            if let WsMessage::Text(txt) = frame
                                && let Ok(val) = serde_json::from_str::<Value>(&txt)
                                && val.pointer("/params/result").is_some()
                            {
                                live_wake.notify_one();
                            }
                        }
                    }
                }
            }
            Err(err) => {
                warn!(error = %err, attempt, "Solana WebSocket connect failed");
            }
        }

        {
            let mut guard = analytics.write().await;
            guard.telemetry.ws_connected = false;
        }

        attempt = attempt.saturating_add(1).min(8);
        let base_ms = 500_u64.saturating_mul(1_u64 << attempt).min(20_000);
        let jitter: u64 = rand::thread_rng().gen_range(0..500);
        tokio::time::sleep(Duration::from_millis(base_ms + jitter)).await;
    }
}

async fn run_slot_discovery(
    config: AppConfig,
    rpc: SolanaRpcClient,
    db: SqlitePool,
    analytics: MarketState,
    live_slot_tx: mpsc::Sender<DiscoveredSlot>,
    backfill_slot_tx: mpsc::Sender<DiscoveredSlot>,
    live_wake: Arc<Notify>,
) {
    let tip_slot = loop {
        match rpc.get_slot().await {
            Ok(s) => break s,
            Err(err) => {
                warn!(error = %err, "initial getSlot failed, retrying");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    };

    let scope = market_checkpoint_id(&config.solana_cluster);
    let checkpoint = load_checkpoint(&db, &scope).await.ok().flatten();
    let saved_tip = checkpoint
        .as_ref()
        .map(|c| c.last_covered_slot.max(0) as u64)
        .filter(|&s| s > 0 && tip_slot.saturating_sub(s) < 60_000);

    let start_live_from = saved_tip.unwrap_or_else(|| tip_slot.saturating_sub(4));
    info!(tip_slot, start_live_from, "starting finalized block stream ingest");

    // 1. Live finalized head streamer
    let rpc_live = rpc.clone();
    tokio::spawn(async move {
        let mut cursor = start_live_from;
        loop {
            match rpc_live.get_slot().await {
                Ok(latest) if latest > cursor => {
                    let from = cursor + 1;
                    let to = latest.min(from + 20);
                    if let Ok(slots) = rpc_live.get_blocks(from, to).await {
                        for s in slots {
                            let _ = live_slot_tx
                                .send(DiscoveredSlot {
                                    slot: s,
                                    discovered_at: Instant::now(),
                                })
                                .await;
                        }
                        cursor = to;
                    }
                }
                Ok(_) => {}
                Err(err) => {
                    debug!(error = %err, "live head getSlot failed");
                }
            }
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(1600)) => {},
                _ = live_wake.notified() => {
                    tokio::time::sleep(Duration::from_millis(600)).await;
                }
            }
        }
    });

    // 1b. Boundary baseline anchor sampling (~5m, ~15m, ~1h ago) before full contiguous backfill
    // so rolling returns and breadth populate immediately for all active tokens.
    let anchor_offsets: &[u64] = &[765, 2265, 9015];
    for &offset in anchor_offsets {
        if tip_slot > offset {
            let a_start = tip_slot - offset;
            let a_end = a_start + 12;
            if let Ok(mut slots) = rpc.get_blocks(a_start, a_end).await {
                slots.sort_unstable_by(|a, b| b.cmp(a));
                for s in slots {
                    let _ = backfill_slot_tx
                        .send(DiscoveredSlot {
                            slot: s,
                            discovered_at: Instant::now(),
                        })
                        .await;
                }
            }
        }
    }

    // 2. Historical finalized block backfill walker toward 6h + baseline window
    let target_floor = chrono::Utc::now().timestamp() - coverage_window_secs(&config);
    let max_backfill_slots =
        (coverage_window_secs(&config) as u64).saturating_mul(4);
    // Live discovery starts after this cursor; backfill owns the cursor slot.
    let mut bf_end = start_live_from;
    let bf_min_slot = tip_slot.saturating_sub(max_backfill_slots);

    while bf_end > bf_min_slot {
        let current_cov_start = {
            let guard = analytics.read().await;
            guard.telemetry.coverage_start_time
        };
        if current_cov_start > 0 && current_cov_start <= target_floor {
            break;
        }

        let bf_start = bf_end.saturating_sub(19).max(bf_min_slot);
        match rpc.get_blocks(bf_start, bf_end).await {
            Ok(mut slots) => {
                // Walk newest-to-oldest so recent 5m/15m/1h windows populate first!
                slots.sort_unstable_by(|a, b| b.cmp(a));
                for s in slots {
                    let _ = backfill_slot_tx
                        .send(DiscoveredSlot {
                            slot: s,
                            discovered_at: Instant::now(),
                        })
                        .await;
                }
                if bf_start <= bf_min_slot {
                    break;
                }
                bf_end = bf_start.saturating_sub(1);
            }
            Err(err) => {
                debug!(error = %err, "backfill getBlocks retry");
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
        }
    }
}

async fn run_block_fetch_stage(
    mut live_rx: mpsc::Receiver<DiscoveredSlot>,
    mut backfill_rx: mpsc::Receiver<DiscoveredSlot>,
    fetch_tx: mpsc::Sender<FetchedBlock>,
    rpc: SolanaRpcClient,
    analytics: MarketState,
    max_workers: usize,
) {
    let mut seen_slots = BTreeSet::new();
    let mut prune_at = 0;
    let worker_sem = Arc::new(Semaphore::new(max_workers));

    loop {
        let Ok(permit) = worker_sem.clone().acquire_owned().await else {
            break;
        };

        let (item, live) = tokio::select! {
            biased;
            Some(item) = live_rx.recv() => (item, true),
            Some(item) = backfill_rx.recv() => (item, false),
            else => break,
        };

        if item.slot >= prune_at {
            seen_slots = seen_slots.split_off(&item.slot.saturating_sub(200_000));
            prune_at = item.slot.saturating_add(4096);
        }
        if !seen_slots.insert(item.slot) {
            continue;
        }

        let rpc_c = rpc.clone();
        let fetch_tx_c = fetch_tx.clone();
        let analytics_c = analytics.clone();

        tokio::spawn(async move {
            let _permit = permit;
            let mut fetched = None;
            for attempt in 0..3u32 {
                match rpc_c.get_block(item.slot).await {
                    Ok(Some(blk)) => {
                        fetched = Some(blk);
                        break;
                    }
                    Ok(None) => break, // skipped slot
                    Err(err) => {
                        debug!(slot = item.slot, attempt, error = %err, "getBlock retry");
                    }
                }
                let backoff_ms = 500_u64.saturating_mul(1_u64 << attempt);
                let jitter: u64 = rand::thread_rng().gen_range(0..250);
                tokio::time::sleep(Duration::from_millis(backoff_ms + jitter)).await;
            }

            {
                let mut guard = analytics_c.write().await;
                guard.telemetry.rpc_throttles = rpc_c.throttle_count.load(Ordering::Relaxed);
            }

            if let Some(block) = fetched {
                let _ = fetch_tx_c
                    .send(FetchedBlock {
                        live,
                        slot: item.slot,
                        discovered_at: item.discovered_at,
                        block,
                    })
                    .await;
            }
        });
    }
}

async fn run_block_decode_stage(
    mut fetch_rx: mpsc::Receiver<FetchedBlock>,
    decode_tx: mpsc::Sender<DecodedBlockBatch>,
) {
    while let Some(item) = fetch_rx.recv().await {
        let (Some(block_time), Some(parent_slot)) = (item.block.block_time, item.block.parent_slot) else {
            warn!(slot = item.slot, "finalized block is missing its timestamp or parent");
            continue;
        };
        let block = MarketBlock { slot: item.slot as i64, parent_slot: parent_slot as i64, block_time };

        let mut all_swaps = Vec::new();
        let mut all_unknown = Vec::new();
        let mut all_hints = HashMap::new();

        for (tx_idx, btx) in item.block.transactions.into_iter().enumerate() {
            if btx.meta.as_ref().is_some_and(|m| m.err.is_some()) {
                continue;
            }
            if !block_tx_mentions_trading_program(&btx) {
                continue;
            }
            let Some(sig) = btx.transaction.signatures.first().cloned() else {
                continue;
            };
            let rpc_tx = RpcTransaction {
                slot: item.slot,
                block_time: Some(block_time),
                transaction: btx.transaction,
                meta: btx.meta,
            };
            let decoded = decode_trade_transaction(&sig, &rpc_tx);
            for (m, dec) in decoded.mint_decimal_hints {
                all_hints.entry(m).or_insert(dec);
            }
            for s in decoded.swaps {
                all_swaps.push((tx_idx, s));
            }
            all_unknown.extend(decoded.unknown_variants);
        }

        let _ = decode_tx
            .send(DecodedBlockBatch {
                live: item.live,
                block,
                discovered_at: item.discovered_at,
                swaps: all_swaps,
                unknown_variants: all_unknown,
                mint_decimal_hints: all_hints,
            })
            .await;
    }
}

async fn run_block_enrich_and_price_stage(
    mut decode_rx: mpsc::Receiver<DecodedBlockBatch>,
    db_tx: mpsc::Sender<ReadyBlockCommit>,
    rpc: SolanaRpcClient,
    db: SqlitePool,
    analytics: MarketState,
    pricing: PricingEngine,
    cluster: String,
) {
    while let Some(batch) = decode_rx.recv().await {
        let now_secs = chrono::Utc::now().timestamp();
        let mut mint_decimals: HashMap<String, u8> = batch.mint_decimal_hints.clone();

        // Save decimal hints from block token balances
        for (mint, dec) in &batch.mint_decimal_hints {
            let need_insert = {
                let guard = analytics.read().await;
                !guard.mints.contains_key(mint)
            };
            if need_insert {
                let _ = upsert_mint_decimals(&db, mint, *dec, "spl-token").await;
                let mut guard = analytics.write().await;
                guard
                    .mints
                    .entry(mint.clone())
                    .or_insert_with(|| MintRow {
                        mint_pubkey: mint.clone(),
                        decimals: *dec,
                        token_program: "spl-token".to_string(),
                        symbol: None,
                        name: None,
                        category: None,
                        image_url: None,
                        coingecko_id: None,
                        spot_price_usd: None,
                        liquidity_usd: None,
                        market_cap_usd: None,
                        metadata_updated_at: None,
                    });
            }
        }

        // Collect unknown pools & missing mint decimals across the entire block
        let mut unknown_pools: HashMap<String, (String, String, String)> = HashMap::new();
        let mut needed_mints = HashSet::new();
        {
            let guard = analytics.read().await;
            for (_, s) in &batch.swaps {
                if !guard.pools.contains_key(&s.pool_pubkey) {
                    unknown_pools.entry(s.pool_pubkey.clone()).or_insert_with(|| {
                        (
                            s.venue.clone(),
                            s.token_x_mint.clone(),
                            s.token_y_mint.clone(),
                        )
                    });
                }
                for m in [&s.mint_in, &s.mint_out] {
                    needed_mints.insert(m.clone());
                    if !mint_decimals.contains_key(m)
                        && let Some(known) = guard.mints.get(m)
                    {
                        mint_decimals.insert(m.clone(), known.decimals);
                    }
                }
            }
        }

        let missing_accounts: Vec<_> = unknown_pools
            .keys()
            .map(String::as_str)
            .chain(
                needed_mints
                    .iter()
                    .filter(|mint| !mint_decimals.contains_key(*mint))
                    .map(String::as_str),
            )
            .collect();
        let mut accounts = HashMap::new();
        for pubkeys in missing_accounts.chunks(100) {
            match rpc.get_multiple_accounts_base64(pubkeys).await {
                Ok(batch) => accounts.extend(batch),
                Err(error) => debug!(%error, "Swap account metadata lookup unavailable"),
            }
        }

        for (pool_pk, (swap_venue, fallback_tx, fallback_ty)) in unknown_pools {
            let mut stored = false;
            if let Some((bytes, owner)) = accounts.remove(&pool_pk) {
                let decoded_with_venue = if owner == DAMM_V2_PROGRAM_ID {
                    decode_damm_v2_pool_account(&bytes)
                        .ok()
                        .map(|d| ("damm_v2", d))
                } else if owner == DLMM_PRO_PROGRAM_ID {
                    decode_dlmm_pro_pool_account(&bytes)
                        .ok()
                        .map(|d| ("dlmm_pro", d))
                } else if owner == DAMM_V1_PROGRAM_ID {
                    decode_damm_v1_pool_account(&bytes)
                        .ok()
                        .map(|d| ("damm_v1", d))
                } else if owner == DBC_PROGRAM_ID {
                    decode_dbc_virtual_pool_account(&bytes, &fallback_ty)
                        .ok()
                        .map(|d| ("dbc", d))
                } else if owner == DLMM_PROGRAM_ID {
                    decode_lb_pair_account(&bytes).ok().map(|d| ("dlmm", d))
                } else {
                    crate::decoder::orca::decode_pool(&owner, &bytes)
                        .or_else(|| crate::decoder::raydium::decode_pool(&owner, &bytes))
                };
                if let Some((venue, decoded_pool)) = decoded_with_venue {
                    let _ = upsert_pool(
                        &db,
                        &pool_pk,
                        venue,
                        &decoded_pool,
                        None,
                        "on_demand",
                        now_secs,
                    )
                    .await;
                    let mut guard = analytics.write().await;
                    guard.pools.insert(
                        pool_pk.clone(),
                        PoolRow {
                            pool_pubkey: pool_pk.clone(),
                            venue: venue.to_string(),
                            token_x_mint: decoded_pool.token_x_mint,
                            token_y_mint: decoded_pool.token_y_mint,
                            reserve_x: decoded_pool.reserve_x,
                            reserve_y: decoded_pool.reserve_y,
                            bin_step: i64::from(decoded_pool.bin_step),
                            active_id: i64::from(decoded_pool.active_id),
                            pair_type: i64::from(decoded_pool.pair_type),
                            token_x_program_flag: i64::from(decoded_pool.token_x_program_flag),
                            token_y_program_flag: i64::from(decoded_pool.token_y_program_flag),
                            liquidity_usd: None,
                            source: "on_demand".to_string(),
                            updated_at: now_secs,
                        },
                    );
                    guard.telemetry.pools_known = guard.pools.len();
                    stored = true;
                }
            }
            if !stored && !fallback_tx.is_empty() && !fallback_ty.is_empty() {
                let _ = upsert_catalog_pool(
                    &db,
                    &pool_pk,
                    &swap_venue,
                    &fallback_tx,
                    &fallback_ty,
                    None,
                    "swap_fallback",
                    now_secs,
                )
                .await;
                let mut guard = analytics.write().await;
                guard.pools.insert(
                    pool_pk.clone(),
                    PoolRow {
                        pool_pubkey: pool_pk,
                        venue: swap_venue,
                        token_x_mint: fallback_tx,
                        token_y_mint: fallback_ty,
                        reserve_x: String::new(),
                        reserve_y: String::new(),
                        bin_step: 0,
                        active_id: 0,
                        pair_type: 0,
                        token_x_program_flag: 0,
                        token_y_program_flag: 0,
                        liquidity_usd: None,
                        source: "swap_fallback".to_string(),
                        updated_at: now_secs,
                    },
                );
                guard.telemetry.pools_known = guard.pools.len();
            }
        }

        for mint in &needed_mints {
            if !mint_decimals.contains_key(mint)
                && let Some((bytes, owner)) = accounts.remove(mint)
                && let Ok(dec) = decode_mint_decimals(&bytes)
            {
                let prog = if owner == TOKEN_2022_PROGRAM_ID {
                    "token-2022"
                } else if owner == SPL_TOKEN_PROGRAM_ID {
                    "spl-token"
                } else {
                    "unknown"
                };
                let _ = upsert_mint_decimals(&db, mint, dec, prog).await;
                mint_decimals.insert(mint.clone(), dec);
                let mut guard = analytics.write().await;
                guard.mints.insert(
                    mint.clone(),
                    MintRow {
                        mint_pubkey: mint.clone(),
                        decimals: dec,
                        token_program: prog.to_string(),
                        symbol: None,
                        name: None,
                        category: None,
                        image_url: None,
                        coingecko_id: None,
                        spot_price_usd: None,
                        liquidity_usd: None,
                        market_cap_usd: None,
                        metadata_updated_at: None,
                    },
                );
            }
        }

        // Batch-enrich CoinGecko metadata ONCE per block for all missing/stale mints (up to 30 per call)
        if !needed_mints.is_empty() {
            let pairs: Vec<(String, u8)> = needed_mints
                .iter()
                .map(|m| (m.clone(), mint_decimals.get(m).copied().unwrap_or(6)))
                .collect();
            let enriched = pricing.enrich_mints_batch(&db, &pairs, now_secs).await;
            if !enriched.is_empty() {
                let mut guard = analytics.write().await;
                for mut row in enriched {
                    if let Some(existing) = guard.mints.get(&row.mint_pubkey)
                        && row.category.is_none()
                    {
                        row.category = existing.category.clone();
                    }
                    guard.mints.insert(row.mint_pubkey.clone(), row);
                }
                guard.telemetry.mints_known = guard.mints.len();
            }
        }

        // Price every swap in the block
        let mut swap_rows = Vec::with_capacity(batch.swaps.len());
        for (tx_idx, mut s) in batch.swaps {
            if matches!(s.venue.as_str(), "orca_swap_v1" | "orca_swap_v2")
                && let Some(pool) = analytics.read().await.pools.get(&s.pool_pubkey)
            {
                s.swap_for_y = pool.token_x_mint == s.mint_in;
            }
            let dec_in = mint_decimals.get(&s.mint_in).copied().unwrap_or(6);
            let dec_out = mint_decimals.get(&s.mint_out).copied().unwrap_or(6);

            let priced = pricing
                .price_swap(SwapPricingInput {
                    mint_in: &s.mint_in,
                    raw_amount_in: s.raw_amount_in,
                    decimals_in: dec_in,
                    mint_out: &s.mint_out,
                    raw_amount_out: s.raw_amount_out,
                    decimals_out: dec_out,
                    block_time: s.block_time,
                })
                .await;

            swap_rows.push(SwapRow {
                cluster: cluster.clone(),
                signature: s.signature,
                instruction_path: s.instruction_path,
                event_ordinal: i64::from(s.event_ordinal),
                slot: s.slot as i64,
                tx_index: Some(tx_idx as i64),
                block_time: s.block_time,
                pool_pubkey: s.pool_pubkey,
                venue: s.venue,
                trader_wallet: if s.trader_wallet.is_empty() {
                    None
                } else {
                    Some(s.trader_wallet)
                },
                variant: s.variant,
                swap_for_y: s.swap_for_y,
                mint_in: s.mint_in,
                mint_out: s.mint_out,
                raw_amount_in: s.raw_amount_in.to_string(),
                raw_amount_out: s.raw_amount_out.to_string(),
                decimals_in: dec_in,
                decimals_out: dec_out,
                quote_mint: priced.quote_mint,
                usd_amount: priced.usd_amount,
                quote_price_usd: priced.quote_price_usd,
                quote_source: priced.quote_source,
                quote_age_secs: priced.quote_age_secs,
                is_priced: priced.is_priced,
                fee_raw: s.fee_raw.to_string(),
                protocol_fee_raw: s.protocol_fee_raw.to_string(),
                fee_bps: s.fee_bps.to_string(),
                created_at: now_secs,
            });
        }

        let _ = db_tx
            .send(ReadyBlockCommit {
                live: batch.live,
                block: batch.block,
                discovered_at: batch.discovered_at,
                swaps: swap_rows,
                unknown_variants: batch.unknown_variants,
            })
            .await;
    }
}

fn coverage_window_secs(config: &AppConfig) -> i64 {
    (config.backfill_hours as i64 * 3600).max(21_600)
        + (config.backfill_baseline_minutes as i64 * 60).max(config.baseline_freshness_secs)
}

async fn run_block_db_writer_stage(
    mut db_rx: mpsc::Receiver<ReadyBlockCommit>,
    db: SqlitePool,
    analytics: MarketState,
    rpc: SolanaRpcClient,
    notify_tx: broadcast::Sender<()>,
    scope: String,
    coverage_secs: i64,
) {
    let mut coverage = coverage::Coverage::default();
    let mut last_pruned = chrono::Utc::now().timestamp();
    match load_market_blocks(&db, &scope, last_pruned - coverage_secs - 7200).await {
        Ok(blocks) => {
            for block in blocks {
                coverage.insert(block);
            }
        }
        Err(error) => warn!(%error, "market coverage could not be loaded"),
    }

    while let Some(item) = db_rx.recv().await {
        let now = chrono::Utc::now().timestamp();
        let newly_inserted = loop {
            match commit_block_swaps(&db, &scope, item.block, &item.swaps, &item.unknown_variants, now).await {
                Ok(swaps) => break swaps,
                Err(error) => {
                    warn!(slot = item.block.slot, %error, "retrying finalized block commit");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        };
        coverage.insert(item.block);
        let Some((latest_slot, start_time, end_time)) = coverage.latest() else { continue };
        if now - last_pruned >= 300 {
            let retained_since = now - coverage_secs - 7200;
            let _ = sqlx::query("DELETE FROM market_blocks WHERE block_time < ?1")
                .bind(retained_since).execute(&db).await;
            coverage.prune(latest_slot - 200_000);
            last_pruned = now;
        }

        let pending_count = count_pending_signatures(&db).await.unwrap_or(0);
        let unknown_count = count_unknown_variants(&db).await.unwrap_or(0);
        let backfill_complete = end_time.saturating_sub(start_time) >= coverage_secs;
        let checkpoint = IngestCheckpoint {
            id: scope.clone(),
            last_covered_slot: latest_slot,
            last_covered_block_time: end_time,
            last_covered_signature: None,
            coverage_start_time: start_time,
            backfill_cursor_signature: None,
            backfill_complete,
            updated_at: now,
        };
        if let Err(error) = save_checkpoint(&db, &checkpoint).await {
            warn!(%error, "market checkpoint could not be saved");
        }

        let mut guard = analytics.write().await;
        let previous_seq = guard.seq;
        let previous_coverage = (guard.as_of_watermark(), guard.telemetry.coverage_start_time, guard.telemetry.coverage_status);
        for swap in newly_inserted {
            guard.insert_swap(swap, item.live);
        }
        guard.telemetry.last_covered_slot = latest_slot;
        guard.telemetry.last_covered_block_time = end_time;
        guard.telemetry.coverage_start_time = start_time;
        guard.telemetry.backfill_complete = backfill_complete;
        guard.telemetry.pending_count = pending_count;
        guard.telemetry.queue_age_ms = item.discovered_at.elapsed().as_millis() as u64;
        guard.telemetry.rpc_throttles = rpc.throttle_count.load(Ordering::Relaxed);
        guard.telemetry.unknown_variants_count = unknown_count;
        guard.telemetry.pools_known = guard.pools.len();
        guard.telemetry.mints_known = guard.mints.len();
        guard.telemetry.coverage_status = if backfill_complete && pending_count == 0 {
            CompletenessStatus::Current
        } else {
            CompletenessStatus::Partial
        };
        let coverage = (guard.as_of_watermark(), start_time, guard.telemetry.coverage_status);
        if coverage != previous_coverage && guard.seq == previous_seq {
            guard.seq += 1;
        }
        let changed = guard.seq != previous_seq;
        drop(guard);
        if changed {
            let _ = notify_tx.send(());
        }
    }
}
