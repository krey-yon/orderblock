mod coverage;
use metrics::{Queue, Stage, observe_duration, set_queue_depth};
pub(crate) mod gaps;
pub(crate) mod metrics;

use crate::analytics::CompletenessStatus;
use crate::config::AppConfig;
use crate::db::{
    IngestCheckpoint, MarketBlock, MintRow, PoolRow, SwapRow, commit_block_swaps,
    count_pending_signatures, count_unknown_variants, load_checkpoint, load_market_blocks,
    save_checkpoint, upsert_catalog_pools_batch, upsert_decoded_pools_batch,
    upsert_mint_decimals_batch, upsert_pools_batch,
};
use crate::decoder::damm_v1::{DAMM_V1_PROGRAM_ID, decode_damm_v1_pool_account};
use crate::decoder::damm_v2::{DAMM_V2_PROGRAM_ID, decode_damm_v2_pool_account};
use crate::decoder::dbc::{DBC_PROGRAM_ID, decode_dbc_virtual_pool_account};
use crate::decoder::decode_trade_transaction;
use crate::decoder::dlmm::{
    DLMM_PROGRAM_ID, DecodedLbPair, DecodedSwapEvent, LB_PAIR_DISCRIMINATOR, RpcBlockResult,
    RpcBlockTx, RpcCompiledInstruction, RpcTransaction, SPL_TOKEN_PROGRAM_ID,
    TOKEN_2022_PROGRAM_ID, UnknownVariantRecord, block_tx_mentions_trading_program,
    decode_lb_pair_account, decode_mint_decimals,
};
use crate::decoder::dlmm_pro::{DLMM_PRO_PROGRAM_ID, decode_dlmm_pro_pool_account};
use crate::market::MarketState;
use crate::pricing::{PricingEngine, SwapPricingInput};
use crate::venues::{TRADING_PROGRAMS, market_checkpoint_id};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use rand::Rng;
use serde::Serialize;
use serde_json::{Value, json};
use sqlx::SqlitePool;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};
use tokio::sync::{Notify, OwnedSemaphorePermit, Semaphore, broadcast, mpsc};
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
    unresolved: usize,
    live: bool,
    live_applied: bool,
    block: MarketBlock,
    discovered_at: Instant,
    swaps: Vec<SwapRow>,
    new_mints: Vec<(String, u8, String)>,
    new_catalog_pools: Vec<(String, String, String, String)>,
    unknown_variants: Vec<UnknownVariantRecord>,
}

struct EndpointSchedule {
    next_request_at: Instant,
    cooldown_until: Instant,
    consecutive_throttles: u32,
}

struct RpcEndpoint {
    label: String,
    url: String,
    semaphore: Arc<Semaphore>,
    schedule: std::sync::Mutex<EndpointSchedule>,
    request_count: AtomicU64,
    throttle_count: AtomicU64,
    failure_count: AtomicU64,
}

enum AttemptError {
    Retryable(String),
    Terminal(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RpcEndpointTelemetry {
    pub label: String,
    pub requests: u64,
    pub throttles: u64,
    pub failures: u64,
    pub in_cooldown: bool,
}

#[derive(Clone)]
pub struct SolanaRpcClient {
    http: reqwest::Client,
    endpoints: Arc<Vec<RpcEndpoint>>,
    commitment: &'static str,
    rr_cursor: Arc<AtomicUsize>,
    per_endpoint_concurrency: usize,
    min_interval: Duration,
    global_min_interval: Option<Duration>,
    global_next_request_at: Arc<std::sync::Mutex<Instant>>,
    daily_credit_budget: Option<u64>,
    daily_counter: Arc<std::sync::Mutex<(i64, u64, u8)>>,
    pub throttle_count: Arc<AtomicU64>,
    pub request_count: Arc<AtomicU64>,
    pub failure_count: Arc<AtomicU64>,
}

impl SolanaRpcClient {
    pub fn new(url: String, max_concurrency: usize, min_interval_ms: u64) -> Self {
        Self::new_pool(vec![url], max_concurrency, min_interval_ms)
    }

    pub fn new_pool(
        urls: Vec<String>,
        max_concurrency_per_endpoint: usize,
        min_interval_ms_per_endpoint: u64,
    ) -> Self {
        Self::new_pool_with_limits(
            urls,
            max_concurrency_per_endpoint,
            min_interval_ms_per_endpoint,
            None,
            None,
        )
    }

    pub fn new_pool_with_limits(
        urls: Vec<String>,
        max_concurrency_per_endpoint: usize,
        min_interval_ms_per_endpoint: u64,
        global_max_rps: Option<u64>,
        daily_credit_budget: Option<u64>,
    ) -> Self {
        assert!(
            !urls.is_empty(),
            "SolanaRpcClient::new_pool requires at least one endpoint URL"
        );
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(25))
            .build()
            .expect("solana reqwest client");
        let per_endpoint_concurrency = max_concurrency_per_endpoint.max(1);
        let now = Instant::now();
        let endpoints = urls
            .into_iter()
            .enumerate()
            .map(|(idx, url)| RpcEndpoint {
                label: format!("rpc#{}", idx + 1),
                url,
                semaphore: Arc::new(Semaphore::new(per_endpoint_concurrency)),
                schedule: std::sync::Mutex::new(EndpointSchedule {
                    next_request_at: now,
                    cooldown_until: now,
                    consecutive_throttles: 0,
                }),
                request_count: AtomicU64::new(0),
                throttle_count: AtomicU64::new(0),
                failure_count: AtomicU64::new(0),
            })
            .collect();

        let global_min_interval = global_max_rps
            .filter(|&rps| rps > 0)
            .map(|rps| Duration::from_nanos((1_000_000_000 / rps).max(1)));
        let today = chrono::Utc::now().timestamp().div_euclid(86_400);

        Self {
            http,
            endpoints: Arc::new(endpoints),
            commitment: crate::config::SolanaCommitment::Finalized.as_str(),
            rr_cursor: Arc::new(AtomicUsize::new(0)),
            per_endpoint_concurrency,
            min_interval: Duration::from_millis(min_interval_ms_per_endpoint),
            global_min_interval,
            global_next_request_at: Arc::new(std::sync::Mutex::new(now)),
            daily_credit_budget: daily_credit_budget.filter(|&b| b > 0),
            daily_counter: Arc::new(std::sync::Mutex::new((today, 0, 0))),
            throttle_count: Arc::new(AtomicU64::new(0)),
            request_count: Arc::new(AtomicU64::new(0)),
            failure_count: Arc::new(AtomicU64::new(0)),
        }
    }

    pub fn with_commitment(mut self, commitment: crate::config::SolanaCommitment) -> Self {
        self.commitment = commitment.as_str();
        self
    }

    pub fn commitment(&self) -> &'static str {
        self.commitment
    }

    pub fn endpoint_count(&self) -> usize {
        self.endpoints.len()
    }

    pub fn total_concurrency(&self) -> usize {
        self.endpoints.len() * self.per_endpoint_concurrency
    }

    pub fn daily_requests(&self) -> u64 {
        let today = chrono::Utc::now().timestamp().div_euclid(86_400);
        let state = self.daily_counter.lock().unwrap_or_else(|e| e.into_inner());
        if state.0 == today { state.1 } else { 0 }
    }

    pub fn daily_credit_budget(&self) -> Option<u64> {
        self.daily_credit_budget
    }

    pub fn daily_budget_exceeded(&self) -> bool {
        self.daily_credit_budget
            .is_some_and(|budget| self.daily_requests() >= budget)
    }

    pub fn endpoint_telemetry(&self) -> Vec<RpcEndpointTelemetry> {
        let now = Instant::now();
        self.endpoints
            .iter()
            .map(|ep| {
                let in_cooldown = {
                    let sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
                    now < sched.cooldown_until
                };
                RpcEndpointTelemetry {
                    label: ep.label.clone(),
                    requests: ep.request_count.load(Ordering::Relaxed),
                    throttles: ep.throttle_count.load(Ordering::Relaxed),
                    failures: ep.failure_count.load(Ordering::Relaxed),
                    in_cooldown,
                }
            })
            .collect()
    }

    pub fn endpoint_stats(&self) -> Vec<(&str, u64, u64, u64)> {
        self.endpoints
            .iter()
            .map(|ep| {
                (
                    ep.label.as_str(),
                    ep.request_count.load(Ordering::Relaxed),
                    ep.throttle_count.load(Ordering::Relaxed),
                    ep.failure_count.load(Ordering::Relaxed),
                )
            })
            .collect()
    }

    async fn wait_global_budget(&self) {
        let Some(interval) = self.global_min_interval else {
            return;
        };
        loop {
            let wait = {
                let mut next = self
                    .global_next_request_at
                    .lock()
                    .unwrap_or_else(|e| e.into_inner());
                let now = Instant::now();
                if *next <= now {
                    *next = now + interval;
                    return;
                }
                *next - now
            };
            tokio::time::sleep(wait).await;
        }
    }

    fn record_daily_request(&self) {
        let day = chrono::Utc::now().timestamp().div_euclid(86_400);
        let mut state = self.daily_counter.lock().unwrap_or_else(|e| e.into_inner());
        if state.0 != day {
            *state = (day, 0, 0);
        }
        state.1 += 1;
        if let Some(budget) = self.daily_credit_budget {
            if state.1 >= budget && state.2 < 2 {
                state.2 = 2;
                warn!(
                    daily_requests = state.1,
                    daily_budget = budget,
                    "Solana RPC daily credit budget reached; pausing historical backfill"
                );
            } else if state.1.saturating_mul(5) >= budget.saturating_mul(4) && state.2 < 1 {
                state.2 = 1;
                warn!(
                    daily_requests = state.1,
                    daily_budget = budget,
                    "Solana RPC daily credit usage reached 80% of configured budget"
                );
            }
        }
    }

    async fn reserve_endpoint_slot(
        &self,
        ep: &RpcEndpoint,
        permit: OwnedSemaphorePermit,
    ) -> OwnedSemaphorePermit {
        loop {
            let wait = {
                let mut sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
                let now = Instant::now();
                let ready_at = sched.next_request_at.max(sched.cooldown_until);
                if now >= ready_at {
                    sched.next_request_at = now + self.min_interval;
                    return permit;
                }
                ready_at - now
            };
            tokio::time::sleep(wait).await;
        }
    }

    async fn acquire_endpoint(
        &self,
        start: usize,
        tried: &[bool],
    ) -> Result<(usize, OwnedSemaphorePermit), String> {
        let n = self.endpoints.len();

        // Pass 1: strict round-robin among untried endpoints that are immediately ready.
        for offset in 0..n {
            let idx = (start + offset) % n;
            if tried[idx] {
                continue;
            }
            let ep = &self.endpoints[idx];
            let ready = {
                let sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
                let now = Instant::now();
                now >= sched.cooldown_until && now >= sched.next_request_at
            };
            if !ready {
                continue;
            }
            if let Ok(permit) = ep.semaphore.clone().try_acquire_owned() {
                let reserved = {
                    let mut sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
                    let now = Instant::now();
                    if now >= sched.cooldown_until && now >= sched.next_request_at {
                        sched.next_request_at = now + self.min_interval;
                        true
                    } else {
                        false
                    }
                };
                if reserved {
                    return Ok((idx, permit));
                }
            }
        }

        // Pass 2: round-robin among untried healthy endpoints with an open concurrency slot.
        for offset in 0..n {
            let idx = (start + offset) % n;
            if tried[idx] {
                continue;
            }
            let ep = &self.endpoints[idx];
            let healthy = {
                let sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
                Instant::now() >= sched.cooldown_until
            };
            if !healthy {
                continue;
            }
            if let Ok(permit) = ep.semaphore.clone().try_acquire_owned() {
                let permit = self.reserve_endpoint_slot(ep, permit).await;
                return Ok((idx, permit));
            }
        }

        // Pass 3: all untried endpoints are busy or cooling down; pick the earliest ready.
        let mut best_idx = None;
        let mut best_ready_at = Instant::now();
        for offset in 0..n {
            let idx = (start + offset) % n;
            if tried[idx] {
                continue;
            }
            let ep = &self.endpoints[idx];
            let ready_at = {
                let sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
                sched.next_request_at.max(sched.cooldown_until)
            };
            if best_idx.is_none() || ready_at < best_ready_at {
                best_idx = Some(idx);
                best_ready_at = ready_at;
            }
        }

        let idx = best_idx.ok_or_else(|| "no rpc endpoints available".to_string())?;
        let ep = &self.endpoints[idx];
        let permit = ep
            .semaphore
            .clone()
            .acquire_owned()
            .await
            .map_err(|_| "rpc semaphore closed".to_string())?;
        let permit = self.reserve_endpoint_slot(ep, permit).await;
        Ok((idx, permit))
    }

    pub async fn call(&self, method: &str, params: Value) -> Result<Value, String> {
        let n = self.endpoints.len();
        let start = self.rr_cursor.fetch_add(1, Ordering::Relaxed) % n;
        let mut tried = vec![false; n];

        for _ in 0..n {
            let (idx, permit) = self.acquire_endpoint(start, &tried).await?;
            tried[idx] = true;
            let ep = &self.endpoints[idx];

            self.wait_global_budget().await;
            self.request_count.fetch_add(1, Ordering::Relaxed);
            ep.request_count.fetch_add(1, Ordering::Relaxed);
            self.record_daily_request();

            let res = self.call_endpoint(ep, method, &params).await;
            drop(permit);

            match res {
                Ok(val) => {
                    let mut sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
                    sched.consecutive_throttles = 0;
                    return Ok(val);
                }
                Err(AttemptError::Terminal(err)) => {
                    ep.failure_count.fetch_add(1, Ordering::Relaxed);
                    self.failure_count.fetch_add(1, Ordering::Relaxed);
                    return Err(err);
                }
                Err(AttemptError::Retryable(err)) => {
                    ep.failure_count.fetch_add(1, Ordering::Relaxed);
                    let now = Instant::now();
                    let has_healthy_untried = (0..n).any(|i| {
                        if tried[i] {
                            return false;
                        }
                        let sched = self.endpoints[i]
                            .schedule
                            .lock()
                            .unwrap_or_else(|e| e.into_inner());
                        now >= sched.cooldown_until
                    });
                    if has_healthy_untried {
                        continue;
                    }
                    self.failure_count.fetch_add(1, Ordering::Relaxed);
                    return Err(err);
                }
            }
        }

        self.failure_count.fetch_add(1, Ordering::Relaxed);
        Err("all rpc endpoints failed".to_string())
    }

    fn record_throttle_cooldown(&self, ep: &RpcEndpoint) {
        self.throttle_count.fetch_add(1, Ordering::Relaxed);
        ep.throttle_count.fetch_add(1, Ordering::Relaxed);
        let now = Instant::now();
        let mut sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
        sched.consecutive_throttles = sched.consecutive_throttles.saturating_add(1).min(5);
        let shift = (sched.consecutive_throttles - 1).min(4);
        let cooldown_ms = (1200_u64 << shift).min(15_000);
        let until = now + Duration::from_millis(cooldown_ms);
        sched.cooldown_until = sched.cooldown_until.max(until);
        sched.next_request_at = sched.next_request_at.max(until);
    }

    fn record_fixed_cooldown(&self, ep: &RpcEndpoint, duration: Duration) {
        let now = Instant::now();
        let mut sched = ep.schedule.lock().unwrap_or_else(|e| e.into_inner());
        let until = now + duration;
        sched.cooldown_until = sched.cooldown_until.max(until);
        sched.next_request_at = sched.next_request_at.max(until);
    }

    async fn call_endpoint(
        &self,
        ep: &RpcEndpoint,
        method: &str,
        params: &Value,
    ) -> Result<Value, AttemptError> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params
        });

        let resp = match self.http.post(&ep.url).json(&body).send().await {
            Ok(resp) => resp,
            Err(e) => {
                self.record_fixed_cooldown(ep, Duration::from_millis(1500));
                return Err(AttemptError::Retryable(format!("http error: {e}")));
            }
        };

        let status = resp.status();
        if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
            self.record_throttle_cooldown(ep);
            return Err(AttemptError::Retryable("rpc_throttled_429".to_string()));
        }

        if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
            warn!(
                endpoint = %ep.label,
                status = %status,
                "Solana RPC endpoint rejected request (auth/quota); cooling down 60s"
            );
            self.record_fixed_cooldown(ep, Duration::from_secs(60));
            return Err(AttemptError::Retryable(format!(
                "rpc_auth_or_quota({status})"
            )));
        }

        if status.is_server_error() {
            self.record_fixed_cooldown(ep, Duration::from_millis(1500));
            return Err(AttemptError::Retryable(format!(
                "rpc_server_error({status})"
            )));
        }

        let mut val: Value = match resp.json().await {
            Ok(val) => val,
            Err(e) => {
                if !status.is_success() {
                    self.record_fixed_cooldown(ep, Duration::from_millis(1500));
                    return Err(AttemptError::Retryable(format!("http status {status}")));
                }
                return Err(AttemptError::Terminal(format!(
                    "json parse error ({status}): {e}"
                )));
            }
        };

        if let Some(err) = val.get("error") {
            let code = err.get("code").and_then(|c| c.as_i64()).unwrap_or_default();
            let msg = err
                .get("message")
                .and_then(|m| m.as_str())
                .unwrap_or("unknown rpc error");
            let msg_lower = msg.to_ascii_lowercase();
            if code == -32429
                || code == 429
                || msg_lower.contains("too many")
                || msg_lower.contains("rate limit")
            {
                self.record_throttle_cooldown(ep);
                return Err(AttemptError::Retryable(format!("rpc_throttled: {msg}")));
            }
            if !status.is_success() {
                self.record_fixed_cooldown(ep, Duration::from_millis(1500));
                return Err(AttemptError::Retryable(format!(
                    "rpc_http_{status}({code}): {msg}"
                )));
            }
            return Err(AttemptError::Terminal(format!("rpc_error({code}): {msg}")));
        }

        if !status.is_success() {
            self.record_fixed_cooldown(ep, Duration::from_millis(1500));
            return Err(AttemptError::Retryable(format!("http status {status}")));
        }

        Ok(val
            .get_mut("result")
            .map(Value::take)
            .unwrap_or(Value::Null))
    }

    pub async fn get_slot(&self) -> Result<u64, String> {
        let res = self
            .call("getSlot", json!([{ "commitment": self.commitment }]))
            .await?;
        res.as_u64()
            .ok_or_else(|| "invalid getSlot result".to_string())
    }

    pub async fn get_blocks(&self, start_slot: u64, end_slot: u64) -> Result<Vec<u64>, String> {
        let res = self
            .call(
                "getBlocks",
                json!([start_slot, end_slot, { "commitment": self.commitment }]),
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
                        "commitment": self.commitment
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

    pub async fn get_account_base64(
        &self,
        pubkey: &str,
    ) -> Result<Option<(Vec<u8>, String)>, String> {
        let res = self
            .call(
                "getAccountInfo",
                json!([pubkey, {"encoding": "base64", "commitment": self.commitment}]),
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
                json!([pubkeys, {"encoding": "base64", "commitment": self.commitment}]),
            )
            .await?;
        let values = res
            .get("value")
            .and_then(Value::as_array)
            .filter(|values| values.len() == pubkeys.len())
            .ok_or_else(|| {
                "getMultipleAccounts returned an unexpected number of accounts".to_string()
            })?;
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
    rpc: SolanaRpcClient,
    db: SqlitePool,
    analytics: MarketState,
    pricing: PricingEngine,
    notify_tx: broadcast::Sender<()>,
) {
    if !config.enable_ingest {
        info!("ingest disabled via ENABLE_INGEST=false");
        return;
    }

    info!(
        commitment = config.solana_commitment.as_str(),
        rpc_endpoints = rpc.endpoint_count(),
        per_endpoint_concurrency = config.rpc_max_concurrency.max(1),
        total_concurrency = rpc.total_concurrency(),
        per_endpoint_min_interval_ms = config.rpc_min_interval_ms,
        global_max_rps = ?config.rpc_global_max_rps,
        daily_credit_budget = ?config.rpc_daily_credit_budget,
        db_retention_hours = config.db_retention_hours,
        "initialized Solana RPC round-robin pool"
    );

    let (live_slot_tx, live_slot_rx) = mpsc::channel::<DiscoveredSlot>(64);
    let (backfill_slot_tx, backfill_slot_rx) = mpsc::channel::<DiscoveredSlot>(64);
    let (fetch_tx, fetch_rx) = mpsc::channel::<FetchedBlock>(64);
    let (decode_tx, decode_rx) = mpsc::channel::<DecodedBlockBatch>(64);
    let (db_tx, db_rx) = mpsc::channel::<ReadyBlockCommit>(256);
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
            let mut ticker = tokio::time::interval(Duration::from_secs(60));
            loop {
                ticker.tick().await;
                pricing_bg.refresh_base_quotes(&db_bg).await;
            }
        });
    }

    // 0b. Periodic CoinGecko Solana DEX catalog & verified category sync.
    {
        let pricing_cat = pricing.clone();
        let db_cat = db.clone();
        let analytics_cat = analytics.clone();
        let notify_cat = notify_tx.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(300));
            loop {
                ticker.tick().await;
                let (pools, mints) = pricing_cat.sync_dex_catalog(&db_cat).await;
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
        let max_workers = rpc.total_concurrency().max(1);
        let ledger = db.clone();
        let notify = notify_tx.clone();
        let scope = market_checkpoint_id(&config.solana_cluster);
        let retention_slots = coverage_window_secs(&config) as u64 * 4;
        tokio::spawn(async move {
            run_block_fetch_stage(
                live_slot_rx,
                backfill_slot_rx,
                fetch_tx,
                rpc_fetch,
                analytics_fetch,
                max_workers,
                ledger,
                scope,
                retention_slots,
                notify,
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
        let metadata_notify = notify_tx.clone();
        tokio::spawn(async move {
            run_block_enrich_and_price_stage(
                decode_rx,
                db_tx,
                rpc_enrich,
                db_enrich,
                analytics_enrich,
                pricing_enrich,
                cluster,
                metadata_notify,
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
        let db_retention_secs = (config.db_retention_hours as i64 * 3600).max(coverage_secs + 7200);
        tokio::spawn(async move {
            run_block_db_writer_stage(
                db_rx,
                db_writer,
                analytics_writer,
                rpc,
                notify_tx,
                scope,
                coverage_secs,
                db_retention_secs,
            )
            .await;
        });
    }
}

async fn seed_dlmm_pools(rpc: &SolanaRpcClient, db: &SqlitePool, analytics: &MarketState) {
    {
        let guard = analytics.read().await;
        if guard.pools.len() >= 10_000 {
            info!(
                pools = guard.pools.len(),
                "using warm SQLite DLMM pool registry"
            );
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
                    "commitment": rpc.commitment(),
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
                if let Err(err) = upsert_pools_batch(db, chunk, "dlmm", "gpa_seed", now_secs).await
                {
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
        let res = rpc
            .call(
                "getProgramAccounts",
                json!([owner, {
                    "commitment": rpc.commitment(),
                    "encoding": "base64",
                    "dataSlice": {"offset": 0, "length": 245},
                    "filters": [{"memcmp": {"offset": 0, "bytes": discriminator}}]
                }]),
            )
            .await;
        let value = match res {
            Ok(value) => value,
            Err(error) => {
                debug!(program = owner, %error, "Whirlpool pool discovery will use swaps and the catalog");
                continue;
            }
        };
        let Some(accounts) = value.as_array() else {
            continue;
        };
        let now = chrono::Utc::now().timestamp();
        let mut rows = Vec::with_capacity(accounts.len());
        for account in accounts {
            let Some(address) = account["pubkey"].as_str() else {
                continue;
            };
            let Some(encoded) = account["account"]["data"][0].as_str() else {
                continue;
            };
            let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(encoded) else {
                continue;
            };
            let Some((_, pool)) = decode_pool(owner, &bytes) else {
                continue;
            };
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
                guard
                    .pools
                    .entry(address.clone())
                    .or_insert_with(|| PoolRow {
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
    let urls = if config.solana_ws_urls.is_empty() {
        vec![config.solana_ws_url.clone()]
    } else {
        config.solana_ws_urls.clone()
    };
    let mut attempt = 0u32;
    let mut ws_idx = 0usize;
    loop {
        let ws_url = &urls[ws_idx];
        match tokio_tungstenite::connect_async(ws_url).await {
            Ok((ws_stream, _)) => {
                attempt = 0;
                info!(
                    endpoint = ws_idx + 1,
                    total = urls.len(),
                    "connected to Solana WebSocket logsSubscribe"
                );
                let (mut write, mut read) = ws_stream.split();
                let mut send_failed = false;

                for (idx, program) in TRADING_PROGRAMS.iter().enumerate() {
                    let prog_id = program.program_id;
                    let sub_msg = json!({
                        "jsonrpc": "2.0",
                        "id": idx + 1,
                        "method": "logsSubscribe",
                        "params": [
                            { "mentions": [prog_id] },
                            { "commitment": config.solana_commitment.as_str() }
                        ]
                    });
                    if write
                        .send(WsMessage::Text(sub_msg.to_string().into()))
                        .await
                        .is_err()
                    {
                        send_failed = true;
                        break;
                    }
                }

                if send_failed {
                    warn!(
                        endpoint = ws_idx + 1,
                        total = urls.len(),
                        "Solana WebSocket logsSubscribe send failed; rotating endpoint"
                    );
                } else {
                    let mut marked_connected = false;
                    let mut rejected_count = 0usize;
                    let ack_deadline = tokio::time::sleep(Duration::from_secs(10));
                    tokio::pin!(ack_deadline);
                    let mut ping_interval = tokio::time::interval(Duration::from_secs(20));
                    loop {
                        tokio::select! {
                            _ = &mut ack_deadline, if !marked_connected => {
                                warn!(
                                    endpoint = ws_idx + 1,
                                    total = urls.len(),
                                    "Solana WebSocket logsSubscribe ACK timed out; rotating endpoint"
                                );
                                break;
                            }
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
                                {
                                    if val.pointer("/params/result").is_some() {
                                        live_wake.notify_one();
                                    } else if let Some(id) = val.get("id").and_then(Value::as_u64)
                                        && (1..=TRADING_PROGRAMS.len() as u64).contains(&id)
                                    {
                                        if val.get("result").is_some() {
                                            if !marked_connected {
                                                marked_connected = true;
                                                let mut guard = analytics.write().await;
                                                guard.telemetry.ws_connected = true;
                                            }
                                        } else if let Some(err) = val.get("error") {
                                            rejected_count += 1;
                                            warn!(
                                                endpoint = ws_idx + 1,
                                                sub_id = id,
                                                error = %err,
                                                "Solana WebSocket logsSubscribe rejected"
                                            );
                                            if !marked_connected && rejected_count >= TRADING_PROGRAMS.len() {
                                                break;
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            Err(err) => {
                warn!(
                    endpoint = ws_idx + 1,
                    total = urls.len(),
                    error = %err,
                    attempt,
                    "Solana WebSocket connect failed"
                );
            }
        }

        ws_idx = (ws_idx + 1) % urls.len();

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

fn live_cursor(tip: u64, saved: Option<u64>) -> u64 {
    saved.unwrap_or_default().clamp(tip.saturating_sub(4), tip)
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

    // Limit startup catch-up on the live queue. The historical walker owns
    // the entire range through this cursor, even after long downtime.
    let start_live_from = live_cursor(tip_slot, saved_tip);
    info!(
        tip_slot,
        start_live_from,
        commitment = config.solana_commitment.as_str(),
        "starting block stream ingest"
    );

    // 1. Live finalized head streamer
    let rpc_live = rpc.clone();
    let analytics_live = analytics.clone();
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
            let ws_up = { analytics_live.read().await.telemetry.ws_connected };
            let idle_ms = if ws_up { 5_000 } else { 1_600 };
            tokio::select! {
                _ = tokio::time::sleep(Duration::from_millis(idle_ms)) => {},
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
    let max_backfill_slots = (coverage_window_secs(&config) as u64).saturating_mul(4);
    // Live discovery starts after this cursor; backfill owns the cursor slot.
    let mut bf_end = start_live_from;
    let bf_min_slot = tip_slot.saturating_sub(max_backfill_slots);

    while bf_end > bf_min_slot {
        let telemetry = analytics.read().await.telemetry.clone();
        if telemetry.last_covered_slot >= tip_slot as i64
            && telemetry.coverage_start_time > 0
            && telemetry.coverage_start_time <= target_floor
        {
            break;
        }

        // Yield the shared RPC budget to live ingest while it is behind.
        if analytics.read().await.telemetry.queue_age_ms > 5_000 {
            tokio::time::sleep(Duration::from_secs(2)).await;
            continue;
        }
        if rpc.daily_budget_exceeded() {
            tokio::time::sleep(Duration::from_secs(30)).await;
            continue;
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

// Bound the drain to the backlog at entry. A busy producer must never
// prevent the newest queued block from getting a fetch permit.
fn take_live_head(
    mut item: DiscoveredSlot,
    queue: &mut mpsc::Receiver<DiscoveredSlot>,
) -> (DiscoveredSlot, Vec<u64>) {
    let mut deferred = Vec::new();
    if item.discovered_at.elapsed() > Duration::from_secs(5) {
        for _ in 0..queue.len() {
            let Ok(next) = queue.try_recv() else { break };
            deferred.push(item.slot);
            item = next;
        }
    }
    (item, deferred)
}

#[allow(clippy::too_many_arguments)]
async fn run_block_fetch_stage(
    mut live_rx: mpsc::Receiver<DiscoveredSlot>,
    mut backfill_rx: mpsc::Receiver<DiscoveredSlot>,
    fetch_tx: mpsc::Sender<FetchedBlock>,
    rpc: SolanaRpcClient,
    analytics: MarketState,
    max_workers: usize,
    db: SqlitePool,
    scope: String,
    retention_slots: u64,
    notify: broadcast::Sender<()>,
) {
    let mut live_since_retry = 0usize;
    let mut seen_slots = BTreeSet::new();
    let mut prune_at = 0;
    let worker_sem = Arc::new(Semaphore::new(max_workers));
    // Backfill and retries share a bounded budget. Retry leases expire after a crash.
    let (retry_tx, mut retry_rx) = mpsc::channel::<DiscoveredSlot>(32);
    let retry_db = db.clone();
    let retry_scope = scope.clone();
    let market = analytics.clone();
    tokio::spawn(async move {
        let mut timer = tokio::time::interval(Duration::from_secs(5));
        loop {
            timer.tick().await;
            let head = market.read().await.telemetry.last_covered_slot.max(0) as u64;
            let floor = head.saturating_sub(retention_slots);
            let Ok(slots) = gaps::due(&retry_db, &retry_scope, floor).await else {
                continue;
            };
            for slot in slots {
                let Ok(permit) = retry_tx.reserve().await else {
                    return;
                };
                if matches!(gaps::claim(&retry_db, &retry_scope, slot).await, Ok(true)) {
                    permit.send(DiscoveredSlot {
                        slot,
                        discovered_at: Instant::now(),
                    });
                }
            }
        }
    });

    loop {
        let Ok(permit) = worker_sem.clone().acquire_owned().await else {
            break;
        };

        // Give recovery a turn even when live discovery continuously fills the queue.
        let (item, live, requeued) = if live_since_retry >= 4
            && let Ok(item) = retry_rx.try_recv()
        {
            (item, false, true)
        } else {
            tokio::select! {
                biased;
                Some(item) = live_rx.recv() => (item,true,false),
                Some(item) = retry_rx.recv() => (item, false, true),
                Some(item) = backfill_rx.recv() => (item,false,false),
                else => break,
            }
        };

        let item = if live {
            let (head, deferred) = take_live_head(item, &mut live_rx);
            if !deferred.is_empty() {
                while let Err(error) = gaps::defer(&db, &scope, &deferred).await {
                    warn!(%error, "failed to persist live backlog");
                    tokio::time::sleep(Duration::from_millis(250)).await;
                }
                for _ in &deferred {
                    metrics::inc_gap();
                }
                let mut guard = analytics.write().await;
                guard.telemetry.backfill_complete = false;
                guard.telemetry.coverage_status = CompletenessStatus::Partial;
                guard.seq += 1;
                drop(guard);
                let _ = notify.send(());
            }
            head
        } else {
            item
        };
        set_queue_depth(Queue::LiveBlocks, live_rx.len());
        set_queue_depth(Queue::BackfillBlocks, backfill_rx.len());
        if !requeued {
            if item.slot >= prune_at {
                seen_slots = seen_slots.split_off(&item.slot.saturating_sub(200_000));
                prune_at = item.slot.saturating_add(4096);
            }
            if !seen_slots.insert(item.slot) {
                continue;
            }
        }

        if requeued {
            metrics::inc_slot_retried();
            live_since_retry = 0;
        } else if live {
            live_since_retry += 1;
        }
        let rpc_c = rpc.clone();
        let fetch_tx_c = fetch_tx.clone();
        let analytics_c = analytics.clone();
        let ledger = db.clone();
        let scope = scope.clone();
        let notify = notify.clone();

        tokio::spawn(async move {
            let _permit = permit;
            let mut fetched = None;
            let started = Instant::now();
            for attempt in 0..3u32 {
                if attempt > 0 {
                    metrics::inc_slot_retried();
                }
                match rpc_c.get_block(item.slot).await {
                    Ok(Some(blk))
                        if blk.block_time.is_some()
                            && blk.parent_slot.is_some_and(|p| p < item.slot) =>
                    {
                        fetched = Some(blk);
                        break;
                    }
                    Ok(_) => debug!(slot = item.slot, "expected finalized block unavailable"),
                    Err(err) => {
                        debug!(slot = item.slot, attempt, error = %err, "getBlock retry");
                    }
                }
                let backoff_ms = 500_u64.saturating_mul(1_u64 << attempt);
                let jitter: u64 = rand::thread_rng().gen_range(0..250);
                tokio::time::sleep(Duration::from_millis(backoff_ms + jitter)).await;
            }

            observe_duration(Stage::RpcFetch, started.elapsed());
            if let Some(block) = fetched {
                metrics::inc_slot_fetched();
                let _ = fetch_tx_c
                    .send(FetchedBlock {
                        live,
                        slot: item.slot,
                        discovered_at: item.discovered_at,
                        block,
                    })
                    .await;
                return;
            }

            metrics::inc_slot_abandoned();
            metrics::inc_gap();
            while let Err(err) = gaps::record(&ledger, &scope, item.slot).await {
                warn!(%err,slot=item.slot,"failed to persist missing slot");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            let mut guard = analytics_c.write().await;
            guard.telemetry.backfill_complete = false;
            guard.telemetry.coverage_status = CompletenessStatus::Partial;
            guard.telemetry.rpc_failures = rpc_c.failure_count.load(Ordering::Relaxed);
            guard.seq += 1;
            let floor =
                (guard.telemetry.last_covered_slot.max(0) as u64).saturating_sub(retention_slots);
            drop(guard);
            set_queue_depth(
                Queue::UnresolvedSlots,
                gaps::count(&ledger, &scope, floor).await.unwrap_or(1) as usize,
            );
            let _ = notify.send(());
        });
    }
}

fn tx_account_key(tx: &RpcBlockTx, index: usize) -> Option<&str> {
    let message_keys = &tx.transaction.message.account_keys;
    if let Some(key) = message_keys.get(index) {
        return Some(key.as_str());
    }
    let loaded = tx.meta.as_ref()?.loaded_addresses.as_ref()?;
    let offset = index.checked_sub(message_keys.len())?;
    if let Some(key) = loaded.writable.get(offset) {
        return Some(key.as_str());
    }
    loaded
        .readonly
        .get(offset.checked_sub(loaded.writable.len())?)
        .map(String::as_str)
}

fn instruction_program_venue(tx: &RpcBlockTx, program_id_index: usize) -> Option<&'static str> {
    let program_id = tx_account_key(tx, program_id_index)?;
    crate::venues::trading_program(program_id).map(|program| program.id)
}

fn instruction_venue_map(tx: &RpcBlockTx) -> HashMap<String, &'static str> {
    let mut map = HashMap::new();
    let mut record = |ix: &RpcCompiledInstruction, path: String| {
        if let Some(venue) = instruction_program_venue(tx, ix.program_id_index) {
            map.insert(path, venue);
        }
    };
    for (outer_idx, ix) in tx.transaction.message.instructions.iter().enumerate() {
        record(ix, outer_idx.to_string());
    }
    if let Some(meta) = tx.meta.as_ref() {
        for group in &meta.inner_instructions {
            for (inner_idx, ix) in group.instructions.iter().enumerate() {
                record(ix, format!("{}.{}", group.index, inner_idx));
            }
        }
    }
    map
}

fn unknown_variant_venue(
    unknown: &UnknownVariantRecord,
    instruction_venues: &HashMap<String, &'static str>,
) -> &'static str {
    if let Some((prefix, _)) = unknown.discriminator_hex.split_once(':')
        && let Some(program) = TRADING_PROGRAMS.iter().find(|program| program.id == prefix)
    {
        return program.id;
    }
    instruction_venues
        .get(&unknown.instruction_path)
        .copied()
        .unwrap_or(metrics::UNATTRIBUTED_VENUE)
}

fn decode_fetched_block(item: FetchedBlock) -> Option<DecodedBlockBatch> {
    let (Some(block_time), Some(parent_slot)) = (item.block.block_time, item.block.parent_slot)
    else {
        warn!(
            slot = item.slot,
            "finalized block is missing its timestamp or parent"
        );
        return None;
    };
    let block = MarketBlock {
        slot: item.slot as i64,
        parent_slot: parent_slot as i64,
        block_time,
    };

    let started = Instant::now();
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
        let instruction_venues = instruction_venue_map(&btx);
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
            if s.variant.ends_with("_fallback") {
                metrics::inc_decoded_fallback();
            } else {
                metrics::inc_decoded_primary();
            }
            if s.fee_raw > 0 {
                metrics::inc_decoded_fee_enriched();
            }
            metrics::inc_venue_decoded_swap(&s.venue);
            all_swaps.push((tx_idx, s));
        }
        for unknown in decoded.unknown_variants {
            let venue = unknown_variant_venue(&unknown, &instruction_venues);
            metrics::inc_venue_unknown_variant(venue);
            all_unknown.push(unknown);
        }
    }

    observe_duration(Stage::Decode, started.elapsed());
    Some(DecodedBlockBatch {
        live: item.live,
        block,
        discovered_at: item.discovered_at,
        swaps: all_swaps,
        unknown_variants: all_unknown,
        mint_decimal_hints: all_hints,
    })
}

async fn run_block_decode_stage(
    mut fetch_rx: mpsc::Receiver<FetchedBlock>,
    decode_tx: mpsc::Sender<DecodedBlockBatch>,
) {
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(2, 8))
        .unwrap_or(4);
    let sem = Arc::new(Semaphore::new(workers));

    while let Some(item) = fetch_rx.recv().await {
        let Ok(permit) = sem.clone().acquire_owned().await else {
            break;
        };
        let decode_tx_c = decode_tx.clone();
        tokio::spawn(async move {
            let _permit = permit;
            match tokio::task::spawn_blocking(move || decode_fetched_block(item)).await {
                Ok(Some(batch)) => {
                    let _ = decode_tx_c.send(batch).await;
                }
                Ok(None) => {}
                Err(error) => warn!(%error, "block decode worker panicked"),
            }
        });
    }
}

fn needs_pool_state_enrichment(venue: &str) -> bool {
    matches!(venue, "dlmm" | "damm_v1" | "damm_v2" | "dlmm_pro" | "dbc")
        || venue.starts_with("orca_")
        || venue.starts_with("raydium_")
}

fn decode_pool_account_for_owner(
    owner: &str,
    bytes: &[u8],
    fallback_ty: &str,
) -> Option<(&'static str, DecodedLbPair)> {
    if owner == DAMM_V2_PROGRAM_ID {
        decode_damm_v2_pool_account(bytes)
            .ok()
            .map(|d| ("damm_v2", d))
    } else if owner == DLMM_PRO_PROGRAM_ID {
        decode_dlmm_pro_pool_account(bytes)
            .ok()
            .map(|d| ("dlmm_pro", d))
    } else if owner == DAMM_V1_PROGRAM_ID {
        decode_damm_v1_pool_account(bytes)
            .ok()
            .map(|d| ("damm_v1", d))
    } else if owner == DBC_PROGRAM_ID {
        decode_dbc_virtual_pool_account(bytes, fallback_ty)
            .ok()
            .map(|d| ("dbc", d))
    } else if owner == DLMM_PROGRAM_ID {
        decode_lb_pair_account(bytes).ok().map(|d| ("dlmm", d))
    } else {
        crate::decoder::orca::decode_pool(owner, bytes)
            .or_else(|| crate::decoder::raydium::decode_pool(owner, bytes))
    }
}

async fn run_pool_state_enrichment_worker(
    mut pool_rx: mpsc::Receiver<Vec<(String, String)>>,
    rpc: SolanaRpcClient,
    db: SqlitePool,
    analytics: MarketState,
) {
    let mut attempted: HashSet<String> = HashSet::new();
    while let Some(first) = pool_rx.recv().await {
        if attempted.len() > 100_000 {
            attempted.clear();
        }
        let mut pending: HashMap<String, String> = HashMap::new();
        for (pool_pk, fallback_ty) in first {
            if attempted.insert(pool_pk.clone()) {
                pending.entry(pool_pk).or_insert(fallback_ty);
            }
        }
        while pending.len() < 100
            && let Ok(next) = pool_rx.try_recv()
        {
            for (pool_pk, fallback_ty) in next {
                if attempted.insert(pool_pk.clone()) {
                    pending.entry(pool_pk).or_insert(fallback_ty);
                }
            }
        }
        if pending.is_empty() {
            continue;
        }

        let keys: Vec<String> = pending.keys().cloned().collect();
        let mut fetched = HashMap::new();
        for chunk in keys.chunks(100) {
            let refs: Vec<&str> = chunk.iter().map(String::as_str).collect();
            match rpc.get_multiple_accounts_base64(&refs).await {
                Ok(batch) => fetched.extend(batch),
                Err(error) => debug!(%error, "Background pool state lookup unavailable"),
            }
        }
        if fetched.is_empty() {
            continue;
        }

        let now_secs = chrono::Utc::now().timestamp();
        let mut decoded_rows: Vec<(String, String, DecodedLbPair)> = Vec::new();
        for (pool_pk, fallback_ty) in pending {
            if let Some((bytes, owner)) = fetched.remove(&pool_pk)
                && let Some((venue, decoded_pool)) =
                    decode_pool_account_for_owner(&owner, &bytes, &fallback_ty)
            {
                decoded_rows.push((pool_pk, venue.to_string(), decoded_pool));
            }
        }
        if decoded_rows.is_empty() {
            continue;
        }

        if let Err(error) =
            upsert_decoded_pools_batch(&db, &decoded_rows, "on_demand", now_secs).await
        {
            warn!(%error, "failed to persist background decoded pool batch");
        }
        let mut guard = analytics.write().await;
        for (pool_pk, venue, decoded_pool) in decoded_rows {
            guard.pools.insert(
                pool_pk.clone(),
                PoolRow {
                    pool_pubkey: pool_pk,
                    venue,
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
        }
        guard.telemetry.pools_known = guard.pools.len();
    }
}

#[allow(clippy::too_many_arguments)]
async fn run_block_enrich_and_price_stage(
    mut decode_rx: mpsc::Receiver<DecodedBlockBatch>,
    db_tx: mpsc::Sender<ReadyBlockCommit>,
    rpc: SolanaRpcClient,
    db: SqlitePool,
    analytics: MarketState,
    pricing: PricingEngine,
    cluster: String,
    metadata_notify: broadcast::Sender<()>,
) {
    let (metadata_tx, mut metadata_rx) = mpsc::channel::<Vec<(String, Option<u8>)>>(32);
    let worker = pricing.clone();
    let metadata_db = db.clone();
    let market = analytics.clone();
    let metadata_ping = metadata_notify.clone();
    tokio::spawn(async move {
        while let Some(batch) = metadata_rx.recv().await {
            let mut pending: HashMap<_, _> = batch.into_iter().collect();
            while pending.len() < 300
                && let Ok(next) = metadata_rx.try_recv()
            {
                pending.extend(next);
            }
            set_queue_depth(Queue::Metadata, metadata_rx.len());
            let pairs: Vec<_> = pending.into_iter().collect();
            let rows = worker
                .enrich_mints_batch(&metadata_db, &pairs, chrono::Utc::now().timestamp())
                .await;
            if rows.is_empty() {
                continue;
            }
            let mut guard = market.write().await;
            for mut row in rows {
                if let Some(existing) = guard.mints.get(&row.mint_pubkey) {
                    row.decimals = existing.decimals;
                    row.token_program = existing.token_program.clone();
                    row.category = row.category.or_else(|| existing.category.clone());
                    row.symbol = row.symbol.or_else(|| existing.symbol.clone());
                    row.name = row.name.or_else(|| existing.name.clone());
                }
                guard.mints.insert(row.mint_pubkey.clone(), row);
            }
            guard.telemetry.mints_known = guard.mints.len();
            guard.seq += 1;
            drop(guard);
            let _ = metadata_ping.send(());
        }
    });

    let (pool_enrich_tx, pool_enrich_rx) = mpsc::channel::<Vec<(String, String)>>(64);
    tokio::spawn(run_pool_state_enrichment_worker(
        pool_enrich_rx,
        rpc.clone(),
        db,
        analytics.clone(),
    ));

    while let Some(batch) = decode_rx.recv().await {
        let started = Instant::now();
        let now_secs = chrono::Utc::now().timestamp();
        let mut mint_decimals = batch.mint_decimal_hints;

        // Collect all mint/pool needs in a single read lock (no RPC or SQLite calls on hot path).
        let mut new_mints: Vec<(String, u8, String)> = Vec::new();
        let mut unknown_pools: HashMap<String, (String, String, String)> = HashMap::new();
        let mut needed_mints = HashSet::new();
        let mut orca_token_x: HashMap<String, String> = HashMap::new();
        {
            let guard = analytics.read().await;
            for (mint, dec) in &mint_decimals {
                if guard.mints.get(mint).is_none_or(|row| row.decimals != *dec) {
                    new_mints.push((mint.clone(), *dec, "spl-token".to_string()));
                }
            }
            for (_, s) in &batch.swaps {
                if !guard.pools.contains_key(&s.pool_pubkey) {
                    unknown_pools
                        .entry(s.pool_pubkey.clone())
                        .or_insert_with(|| {
                            (
                                s.venue.clone(),
                                s.token_x_mint.clone(),
                                s.token_y_mint.clone(),
                            )
                        });
                } else if matches!(s.venue.as_str(), "orca_swap_v1" | "orca_swap_v2")
                    && !orca_token_x.contains_key(&s.pool_pubkey)
                    && let Some(pool) = guard.pools.get(&s.pool_pubkey)
                {
                    orca_token_x.insert(s.pool_pubkey.clone(), pool.token_x_mint.clone());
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

        // Only query RPC on the hot path if transaction token balances omitted mint decimals.
        let missing_mint_pubkeys: Vec<String> = needed_mints
            .iter()
            .filter(|mint| !mint_decimals.contains_key(*mint))
            .cloned()
            .collect();
        if !missing_mint_pubkeys.is_empty() {
            let mut accounts = HashMap::new();
            for chunk in missing_mint_pubkeys.chunks(100) {
                let refs: Vec<&str> = chunk.iter().map(String::as_str).collect();
                match rpc.get_multiple_accounts_base64(&refs).await {
                    Ok(batch) => accounts.extend(batch),
                    Err(error) => debug!(%error, "Swap mint decimals lookup unavailable"),
                }
            }
            for mint in &missing_mint_pubkeys {
                if let Some((bytes, owner)) = accounts.remove(mint)
                    && matches!(owner.as_str(), SPL_TOKEN_PROGRAM_ID | TOKEN_2022_PROGRAM_ID)
                    && let Ok(dec) = decode_mint_decimals(&bytes)
                {
                    let prog = if owner == TOKEN_2022_PROGRAM_ID {
                        "token-2022"
                    } else {
                        "spl-token"
                    };
                    mint_decimals.insert(mint.clone(), dec);
                    new_mints.push((mint.clone(), dec, prog.to_string()));
                }
            }
        }

        // Prepare instant fallback catalog pool rows and queue deep pool-state RPC fetch asynchronously.
        let mut new_catalog_pools: Vec<(String, String, String, String)> = Vec::new();
        let mut pool_enrich_batch: Vec<(String, String)> = Vec::new();
        for (pool_pk, (swap_venue, fallback_tx, fallback_ty)) in unknown_pools {
            if needs_pool_state_enrichment(&swap_venue) {
                pool_enrich_batch.push((pool_pk.clone(), fallback_ty.clone()));
            }
            if !fallback_tx.is_empty() && !fallback_ty.is_empty() {
                new_catalog_pools.push((pool_pk, swap_venue, fallback_tx, fallback_ty));
            }
        }
        if !pool_enrich_batch.is_empty() {
            let _ = pool_enrich_tx.try_send(pool_enrich_batch);
        }

        if !new_mints.is_empty() || !new_catalog_pools.is_empty() {
            let mut guard = analytics.write().await;
            for (mint, dec, prog) in &new_mints {
                guard
                    .mints
                    .entry(mint.clone())
                    .and_modify(|row| {
                        row.decimals = *dec;
                        if row.token_program == "unknown" {
                            row.token_program = prog.clone();
                        }
                    })
                    .or_insert_with(|| MintRow {
                        mint_pubkey: mint.clone(),
                        decimals: *dec,
                        token_program: prog.clone(),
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
            for (pool_pk, swap_venue, fallback_tx, fallback_ty) in &new_catalog_pools {
                guard
                    .pools
                    .entry(pool_pk.clone())
                    .or_insert_with(|| PoolRow {
                        pool_pubkey: pool_pk.clone(),
                        venue: swap_venue.clone(),
                        token_x_mint: fallback_tx.clone(),
                        token_y_mint: fallback_ty.clone(),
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
                    });
            }
            guard.telemetry.mints_known = guard.mints.len();
            guard.telemetry.pools_known = guard.pools.len();
        }

        // Metadata is optional. A saturated worker must never stall finalized swaps.
        let pairs = needed_mints
            .into_iter()
            .map(|mint| {
                let decimals = mint_decimals.get(&mint).copied();
                (mint, decimals)
            })
            .collect::<Vec<_>>();
        if !pairs.is_empty() {
            let _ = metadata_tx.try_send(pairs);
        }
        let mut unresolved = 0;
        // Price every swap in the block
        let mut swap_rows = Vec::with_capacity(batch.swaps.len());
        for (tx_idx, mut s) in batch.swaps {
            if matches!(s.venue.as_str(), "orca_swap_v1" | "orca_swap_v2")
                && let Some(token_x_mint) = orca_token_x.get(&s.pool_pubkey)
            {
                s.swap_for_y = token_x_mint == &s.mint_in;
            }
            let (Some(&dec_in), Some(&dec_out)) = (
                mint_decimals.get(&s.mint_in),
                mint_decimals.get(&s.mint_out),
            ) else {
                // Preserve known executions and replay this slot after mint resolution.
                metrics::inc_unknown_decimal_skip();
                unresolved += 1;
                continue;
            };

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

        let live_applied = if batch.live && !swap_rows.is_empty() {
            let applying = Instant::now();
            let changed = {
                let mut guard = analytics.write().await;
                let changed = guard.insert_swaps_batch(swap_rows.iter().cloned(), true);
                guard.telemetry.queue_age_ms = batch.discovered_at.elapsed().as_millis() as u64;
                guard.telemetry.rpc_throttles = rpc.throttle_count.load(Ordering::Relaxed);
                guard.telemetry.rpc_requests = rpc.request_count.load(Ordering::Relaxed);
                guard.telemetry.rpc_failures = rpc.failure_count.load(Ordering::Relaxed);
                changed
            };
            observe_duration(Stage::AnalyticsApply, applying.elapsed());
            observe_duration(Stage::EndToEnd, batch.discovered_at.elapsed());
            if changed {
                let _ = metadata_notify.send(());
            }
            true
        } else {
            false
        };

        set_queue_depth(
            Queue::Metadata,
            metadata_tx.max_capacity() - metadata_tx.capacity(),
        );
        observe_duration(Stage::Enrich, started.elapsed());
        let _ = db_tx
            .send(ReadyBlockCommit {
                unresolved,
                live: batch.live,
                live_applied,
                block: batch.block,
                discovered_at: batch.discovered_at,
                swaps: swap_rows,
                new_mints,
                new_catalog_pools,
                unknown_variants: batch.unknown_variants,
            })
            .await;
    }
}

pub(crate) async fn restore_coverage(
    db: &SqlitePool,
    scope: &str,
    config: &AppConfig,
    now: i64,
) -> Result<Option<IngestCheckpoint>, sqlx::Error> {
    let window = coverage_window_secs(config);
    let mut coverage = coverage::Coverage::default();
    for block in load_market_blocks(db, scope, now - window - 7200).await? {
        coverage.insert(block);
    }
    let latest = coverage.latest();
    let floor = latest.map_or(0, |(slot, _, _)| {
        (slot as u64).saturating_sub(window as u64 * 4)
    });
    let unresolved = gaps::count(db, scope, floor).await?;
    set_queue_depth(Queue::UnresolvedSlots, unresolved as usize);
    Ok(latest.map(|(slot, start, end)| IngestCheckpoint {
        id: scope.into(),
        last_covered_slot: slot,
        last_covered_block_time: end,
        coverage_start_time: start,
        backfill_complete: unresolved == 0 && end - start >= window && now - end <= 120,
        last_covered_signature: None,
        backfill_cursor_signature: None,
        updated_at: now,
    }))
}

pub(crate) fn coverage_window_secs(config: &AppConfig) -> i64 {
    (config.backfill_hours as i64 * 3600).max(21_600)
        + (config.backfill_baseline_minutes as i64 * 60).max(config.baseline_freshness_secs)
}

#[allow(clippy::too_many_arguments)]
async fn run_block_db_writer_stage(
    mut db_rx: mpsc::Receiver<ReadyBlockCommit>,
    db: SqlitePool,
    analytics: MarketState,
    rpc: SolanaRpcClient,
    notify_tx: broadcast::Sender<()>,
    scope: String,
    coverage_secs: i64,
    db_retention_secs: i64,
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
        let started = Instant::now();
        if let Err(error) = upsert_mint_decimals_batch(&db, &item.new_mints).await {
            warn!(%error, "failed to persist batch mint decimals");
        }
        if let Err(error) =
            upsert_catalog_pools_batch(&db, &item.new_catalog_pools, "swap_fallback", now).await
        {
            warn!(%error, "failed to persist batch fallback pools");
        }
        if item.unresolved > 0 {
            while let Err(error) = gaps::record(&db, &scope, item.block.slot as u64).await {
                warn!(%error,"failed to persist unresolved mint slot");
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
        let newly_inserted = loop {
            match commit_block_swaps(
                &db,
                &scope,
                item.block,
                item.unresolved == 0,
                &item.swaps,
                &item.unknown_variants,
                now,
            )
            .await
            {
                Ok(swaps) => break swaps,
                Err(error) => {
                    warn!(slot = item.block.slot, %error, "retrying finalized block commit");
                    tokio::time::sleep(Duration::from_secs(1)).await;
                }
            }
        };
        if item.unresolved == 0 {
            coverage.insert(item.block);
        }
        observe_duration(Stage::DbWrite, started.elapsed());
        let (latest_slot, start_time, end_time) = coverage.latest().unwrap_or_default();
        let floor = (latest_slot as u64).saturating_sub(coverage_secs as u64 * 4);
        let gaps = gaps::count(&db, &scope, floor).await.unwrap_or(1);
        set_queue_depth(Queue::UnresolvedSlots, gaps as usize);

        if now - last_pruned >= 30 {
            let retain_since = now - db_retention_secs;
            let prune_started = Instant::now();
            let mut total_pruned = crate::db::PruneStats::default();
            let mut batches = 0usize;
            loop {
                match crate::db::prune_old_records(&db, retain_since, &scope, floor, 10_000).await {
                    Ok(stats) => {
                        total_pruned.swaps_deleted += stats.swaps_deleted;
                        total_pruned.quotes_deleted += stats.quotes_deleted;
                        total_pruned.unknown_variants_deleted += stats.unknown_variants_deleted;
                        total_pruned.market_blocks_deleted += stats.market_blocks_deleted;
                        total_pruned.slot_gaps_deleted += stats.slot_gaps_deleted;
                        batches += 1;
                        let batch_full = stats.swaps_deleted >= 10_000
                            || stats.quotes_deleted >= 10_000
                            || stats.unknown_variants_deleted >= 10_000;
                        if !batch_full
                            || batches >= 4
                            || prune_started.elapsed() >= Duration::from_millis(250)
                        {
                            break;
                        }
                    }
                    Err(error) => {
                        warn!(%error, "periodic SQLite retention prune failed");
                        break;
                    }
                }
            }
            crate::db::checkpoint_wal(&db).await;
            metrics::add_gaps_expired(total_pruned.slot_gaps_deleted);
            if total_pruned.total_deleted() > 0 {
                info!(
                    swaps = total_pruned.swaps_deleted,
                    quotes = total_pruned.quotes_deleted,
                    unknown_variants = total_pruned.unknown_variants_deleted,
                    market_blocks = total_pruned.market_blocks_deleted,
                    slot_gaps = total_pruned.slot_gaps_deleted,
                    batches,
                    "pruned expired SQLite records"
                );
            }
            coverage.prune(latest_slot.saturating_sub(200_000));
            last_pruned = now;
        }

        let pending_count = count_pending_signatures(&db).await.unwrap_or(0);
        let unknown_count = count_unknown_variants(&db).await.unwrap_or(0);
        set_queue_depth(Queue::PendingSignatures, pending_count.max(0) as usize);
        let backfill_complete = gaps == 0
            && end_time.saturating_sub(start_time) >= coverage_secs
            && now - end_time <= 120;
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
        if latest_slot > 0
            && let Err(error) = save_checkpoint(&db, &checkpoint).await
        {
            warn!(%error, "market checkpoint could not be saved");
        }

        let mut guard = analytics.write().await;
        let applying = Instant::now();
        let previous_seq = guard.seq;
        let previous_coverage = (
            guard.as_of_watermark(),
            guard.telemetry.coverage_start_time,
            guard.telemetry.coverage_status,
        );
        if !item.live_applied && !newly_inserted.is_empty() {
            guard.insert_swaps_batch(newly_inserted, item.live);
        }
        guard.telemetry.last_covered_slot = latest_slot;
        guard.telemetry.last_covered_block_time = end_time;
        guard.telemetry.coverage_start_time = start_time;
        guard.telemetry.backfill_complete = backfill_complete;
        guard.telemetry.pending_count = pending_count;
        if item.live && !item.live_applied {
            guard.telemetry.queue_age_ms = item.discovered_at.elapsed().as_millis() as u64;
        }
        guard.telemetry.rpc_throttles = rpc.throttle_count.load(Ordering::Relaxed);
        guard.telemetry.rpc_requests = rpc.request_count.load(Ordering::Relaxed);
        guard.telemetry.rpc_failures = rpc.failure_count.load(Ordering::Relaxed);
        guard.telemetry.unknown_variants_count = unknown_count;
        guard.telemetry.pools_known = guard.pools.len();
        guard.telemetry.mints_known = guard.mints.len();
        guard.telemetry.coverage_status = if backfill_complete && pending_count == 0 {
            CompletenessStatus::Current
        } else {
            CompletenessStatus::Partial
        };
        let coverage = (
            guard.as_of_watermark(),
            start_time,
            guard.telemetry.coverage_status,
        );
        if coverage != previous_coverage && guard.seq == previous_seq {
            guard.seq += 1;
        }
        let changed = guard.seq != previous_seq;
        drop(guard);
        if !item.live_applied {
            observe_duration(Stage::AnalyticsApply, applying.elapsed());
            observe_duration(Stage::EndToEnd, item.discovered_at.elapsed());
        }
        if changed {
            let _ = notify_tx.send(());
        }
    }
}

#[cfg(test)]
mod cursor_tests {
    use super::{DiscoveredSlot, Duration, Instant, live_cursor, mpsc, take_live_head};

    #[test]
    fn stale_queue_prioritizes_newest_and_preserves_skipped_slots() {
        let (tx, mut rx) = mpsc::channel(64);
        let slot = |slot, age| DiscoveredSlot {
            slot,
            discovered_at: Instant::now() - Duration::from_secs(age),
        };
        for n in 2..=65 {
            tx.try_send(slot(n, 6)).unwrap();
        }
        let (first, skipped) = take_live_head(slot(0, 0), &mut rx);
        assert_eq!(first.slot, 0);
        assert!(skipped.is_empty());
        let (head, skipped) = take_live_head(slot(1, 6), &mut rx);
        assert_eq!(head.slot, 65);
        assert_eq!(skipped, (1..65).collect::<Vec<_>>());
        assert!(rx.is_empty());
    }

    #[test]
    fn startup_keeps_recent_cursor_and_routes_downtime_to_backfill() {
        assert_eq!(live_cursor(2000, Some(362)), 1996);
        assert_eq!(live_cursor(2000, Some(1999)), 1999);
        assert_eq!(live_cursor(2000, Some(2010)), 2000);
        assert_eq!(live_cursor(2, None), 0);
    }
}

#[cfg(test)]
mod venue_capture_tests {
    use super::{
        HashMap, RpcBlockTx, UnknownVariantRecord, instruction_venue_map,
        metrics::UNATTRIBUTED_VENUE, unknown_variant_venue,
    };

    fn unknown(discriminator_hex: &str, instruction_path: &str) -> UnknownVariantRecord {
        UnknownVariantRecord {
            signature: "sig".to_string(),
            instruction_path: instruction_path.to_string(),
            discriminator_hex: discriminator_hex.to_string(),
            slot: 1,
            block_time: Some(1),
            raw_b64: String::new(),
        }
    }

    #[test]
    fn attributes_unknown_variants_by_prefixed_venue_then_instruction_path() {
        let instruction_venues = HashMap::from([("0".to_string(), "damm_v2")]);
        assert_eq!(
            unknown_variant_venue(&unknown("dlmm:event_cpi_drift", "0"), &instruction_venues),
            "dlmm"
        );
        assert_eq!(
            unknown_variant_venue(
                &unknown("orca_whirlpool:deadbeef", "0.1"),
                &instruction_venues
            ),
            "orca_whirlpool"
        );
        assert_eq!(
            unknown_variant_venue(&unknown("deadbeefdeadbeef", "0"), &instruction_venues),
            "damm_v2"
        );
        assert_eq!(
            unknown_variant_venue(&unknown("deadbeefdeadbeef", "9.9"), &instruction_venues),
            UNATTRIBUTED_VENUE
        );
    }

    #[test]
    fn maps_outer_and_inner_instruction_paths_to_venues() {
        let tx: RpcBlockTx = serde_json::from_value(serde_json::json!({
            "transaction": {
                "message": {
                    "accountKeys": [
                        "LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo",
                        "cpamdpZCGKUy5JxQXB4dcpGPiikHawvSWAd6mEn1sGG"
                    ],
                    "instructions": [{ "programIdIndex": 0, "data": "" }]
                },
                "signatures": ["sig"]
            },
            "meta": {
                "err": null,
                "loadedAddresses": null,
                "innerInstructions": [{
                    "index": 0,
                    "instructions": [{ "programIdIndex": 1, "data": "" }]
                }]
            }
        }))
        .unwrap();
        let map = instruction_venue_map(&tx);
        assert_eq!(map.get("0").copied(), Some("dlmm"));
        assert_eq!(map.get("0.0").copied(), Some("damm_v2"));
    }
}

#[cfg(test)]
mod rpc_pool_tests {
    use super::SolanaRpcClient;
    use axum::extract::{Path, State};
    use axum::http::StatusCode;
    use axum::response::{IntoResponse, Response};
    use axum::routing::post;
    use axum::{Json, Router};
    use serde_json::{Value, json};
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    #[derive(Clone)]
    enum MockBehavior {
        Ok,
        Status(StatusCode),
        RpcError { code: i64, message: &'static str },
    }

    #[derive(Clone)]
    struct MockServerState {
        behaviors: Arc<Vec<MockBehavior>>,
        hits: Arc<std::sync::Mutex<Vec<usize>>>,
    }

    async fn handle_rpc(Path(idx): Path<usize>, State(state): State<MockServerState>) -> Response {
        {
            let mut hits = state.hits.lock().unwrap();
            hits.push(idx);
        }
        match state.behaviors[idx] {
            MockBehavior::Ok => (
                StatusCode::OK,
                Json(json!({ "jsonrpc": "2.0", "id": 1, "result": idx as u64 })),
            )
                .into_response(),
            MockBehavior::Status(code) => (code, "mock error").into_response(),
            MockBehavior::RpcError { code, message } => (
                StatusCode::OK,
                Json(json!({
                    "jsonrpc": "2.0",
                    "id": 1,
                    "error": { "code": code, "message": message }
                })),
            )
                .into_response(),
        }
    }

    async fn spawn_mock_rpc(
        behaviors: Vec<MockBehavior>,
    ) -> (Vec<String>, Arc<std::sync::Mutex<Vec<usize>>>) {
        let count = behaviors.len();
        let hits = Arc::new(std::sync::Mutex::new(Vec::new()));
        let state = MockServerState {
            behaviors: Arc::new(behaviors),
            hits: hits.clone(),
        };
        let app = Router::new()
            .route("/rpc/{idx}", post(handle_rpc))
            .with_state(state);
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind mock rpc");
        let addr = listener.local_addr().expect("mock addr");
        tokio::spawn(async move {
            let _ = axum::serve(listener, app).await;
        });
        let urls = (0..count)
            .map(|idx| format!("http://{addr}/rpc/{idx}"))
            .collect();
        (urls, hits)
    }

    #[tokio::test]
    async fn distributes_requests_in_strict_round_robin_order() {
        let (urls, hits) = spawn_mock_rpc(vec![MockBehavior::Ok; 4]).await;
        let client = SolanaRpcClient::new_pool(urls, 2, 0);

        for _ in 0..12 {
            let _ = client.call("getSlot", json!([])).await.unwrap();
        }

        let recorded = hits.lock().unwrap().clone();
        assert_eq!(recorded, vec![0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3]);
        let stats = client.endpoint_stats();
        assert_eq!(stats.len(), 4);
        for (_, reqs, throttles, failures) in stats {
            assert_eq!(reqs, 3);
            assert_eq!(throttles, 0);
            assert_eq!(failures, 0);
        }
    }

    #[tokio::test]
    async fn paces_endpoints_independently_for_parallel_throughput() {
        let (urls, hits) = spawn_mock_rpc(vec![MockBehavior::Ok; 4]).await;
        let client = SolanaRpcClient::new_pool(urls, 1, 250);

        let started = Instant::now();
        let (r0, r1, r2, r3) = tokio::join!(
            client.call("getSlot", json!([])),
            client.call("getSlot", json!([])),
            client.call("getSlot", json!([])),
            client.call("getSlot", json!([])),
        );
        let elapsed = started.elapsed();

        assert!(r0.is_ok() && r1.is_ok() && r2.is_ok() && r3.is_ok());
        assert!(
            elapsed < Duration::from_millis(200),
            "parallel calls across 4 endpoints took {:?}, expected < 200ms",
            elapsed
        );
        let mut recorded = hits.lock().unwrap().clone();
        recorded.sort_unstable();
        assert_eq!(recorded, vec![0, 1, 2, 3]);
    }

    #[tokio::test]
    async fn fails_over_on_429_and_skips_cooled_down_endpoint() {
        let (urls, hits) = spawn_mock_rpc(vec![
            MockBehavior::Status(StatusCode::TOO_MANY_REQUESTS),
            MockBehavior::Ok,
            MockBehavior::Ok,
            MockBehavior::Ok,
        ])
        .await;
        let client = SolanaRpcClient::new_pool(urls, 2, 0);

        // First call starts on endpoint 0 (429), fails over immediately to endpoint 1.
        let res = client.call("getSlot", json!([])).await.unwrap();
        assert_eq!(res, Value::from(1));
        assert_eq!(client.throttle_count.load(Ordering::Relaxed), 1);
        assert_eq!(client.failure_count.load(Ordering::Relaxed), 0);

        // Next 6 calls should skip endpoint 0 while it is in cooldown.
        for _ in 0..6 {
            assert!(client.call("getSlot", json!([])).await.is_ok());
        }

        let recorded = hits.lock().unwrap().clone();
        assert_eq!(recorded.iter().filter(|&&idx| idx == 0).count(), 1);
        assert_eq!(recorded.len(), 8);
    }

    #[tokio::test]
    async fn fails_over_immediately_on_403_auth_or_quota_error() {
        let (urls, hits) = spawn_mock_rpc(vec![
            MockBehavior::Status(StatusCode::FORBIDDEN),
            MockBehavior::Ok,
        ])
        .await;
        let client = SolanaRpcClient::new_pool(urls, 2, 0);

        let res = client.call("getSlot", json!([])).await.unwrap();
        assert_eq!(res, Value::from(1));
        assert_eq!(client.failure_count.load(Ordering::Relaxed), 0);

        let recorded = hits.lock().unwrap().clone();
        assert_eq!(recorded, vec![0, 1]);
    }

    #[tokio::test]
    async fn does_not_failover_on_terminal_json_rpc_error() {
        let (urls, hits) = spawn_mock_rpc(vec![
            MockBehavior::RpcError {
                code: -32009,
                message: "Slot was skipped",
            },
            MockBehavior::Ok,
            MockBehavior::Ok,
            MockBehavior::Ok,
        ])
        .await;
        let client = SolanaRpcClient::new_pool(urls, 2, 0);

        let err = client.call("getBlock", json!([1])).await.unwrap_err();
        assert!(err.contains("-32009"));
        assert!(err.contains("Slot was skipped"));
        assert_eq!(client.failure_count.load(Ordering::Relaxed), 1);

        let recorded = hits.lock().unwrap().clone();
        assert_eq!(recorded, vec![0]);
    }

    #[tokio::test]
    async fn enforces_global_max_rps_across_pool() {
        let (urls, _hits) = spawn_mock_rpc(vec![MockBehavior::Ok; 4]).await;
        // 4 endpoints, no per-endpoint delay, but aggregate capped at 10 req/s (100ms spacing).
        let client = SolanaRpcClient::new_pool_with_limits(urls, 4, 0, Some(10), None);

        let started = Instant::now();
        for _ in 0..4 {
            assert!(client.call("getSlot", json!([])).await.is_ok());
        }
        let elapsed = started.elapsed();
        assert!(
            elapsed >= Duration::from_millis(250),
            "4 calls at 10 global rps took only {:?}",
            elapsed
        );
    }

    #[tokio::test]
    async fn tracks_daily_credit_budget_and_endpoint_telemetry() {
        let (urls, _hits) = spawn_mock_rpc(vec![MockBehavior::Ok; 2]).await;
        let client = SolanaRpcClient::new_pool_with_limits(urls, 2, 0, None, Some(3));

        assert_eq!(client.daily_requests(), 0);
        assert_eq!(client.daily_credit_budget(), Some(3));
        assert!(!client.daily_budget_exceeded());

        for _ in 0..3 {
            assert!(client.call("getSlot", json!([])).await.is_ok());
        }
        assert_eq!(client.daily_requests(), 3);
        assert!(client.daily_budget_exceeded());

        let telemetry = client.endpoint_telemetry();
        assert_eq!(telemetry.len(), 2);
        assert_eq!(telemetry[0].label, "rpc#1");
        assert_eq!(telemetry[1].label, "rpc#2");
        assert_eq!(telemetry[0].requests + telemetry[1].requests, 3);
    }
}
