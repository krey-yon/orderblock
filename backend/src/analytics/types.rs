use crate::venues::Market;
use serde::{Deserialize, Serialize};

pub const SCHEMA_VERSION: u32 = 1;
pub const VENUE_LABEL: &str =
    "Solana Mainnet · Meteora Aggregated (DLMM · DAMM v2 · DLMM Pro · DAMM v1 · DBC)";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum TimeWindow {
    #[serde(rename = "5m")]
    M5,
    #[serde(rename = "15m")]
    M15,
    #[serde(rename = "1h")]
    H1,
    #[serde(rename = "6h")]
    H6,
}

impl TimeWindow {
    pub fn secs(self) -> i64 {
        match self {
            Self::M5 => 300,
            Self::M15 => 900,
            Self::H1 => 3600,
            Self::H6 => 21_600,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::M5 => "5m",
            Self::M15 => "15m",
            Self::H1 => "1h",
            Self::H6 => "6h",
        }
    }

    pub fn candle_secs(self) -> i64 {
        match self {
            Self::M5 => 15,
            Self::M15 => 60,
            Self::H1 => 180,
            Self::H6 => 900,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
#[serde(rename_all = "snake_case")]
pub enum RankingMode {
    Gainers,
    Losers,
    MostTraded,
    TopSellers,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CompletenessStatus {
    Synchronizing,
    Partial,
    Current,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThresholdsInfo {
    pub min_liquidity_usd: f64,
    pub min_swaps_window: usize,
    pub quote_freshness_secs: i64,
    pub baseline_freshness_secs: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct BreadthInfo {
    pub advancing: usize,
    pub declining: usize,
    pub unchanged: usize,
    pub eligible: usize,
    pub excluded: usize,
    pub total_observed: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GroupMetric {
    pub id: String,
    pub label: String,
    pub benchmark: String,
    pub return_pct: Option<f64>,
    pub advancing: usize,
    pub eligible: usize,
    pub volume_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TokenRow {
    pub rank: usize,
    pub mint: String,
    pub symbol: String,
    pub name: String,
    pub category: String,
    pub quote_mint: Option<String>,
    pub quote_symbol: Option<String>,
    pub decimals: u8,
    pub price_usd: Option<f64>,
    pub baseline_price_usd: Option<f64>,
    pub return_pct: Option<f64>,
    pub buy_usd: f64,
    pub sell_usd: f64,
    pub volume_usd: f64,
    pub net_flow_usd: f64,
    pub swaps: usize,
    pub unique_signatures: usize,
    pub unpriced_swaps: usize,
    pub liquidity_usd: Option<f64>,
    pub reference_pool: Option<String>,
    pub eligible: bool,
    pub venues: Vec<String>,
    pub vwap_usd: Option<f64>,
    #[serde(default)]
    pub directional_cvd_usd: f64,
    #[serde(default)]
    pub ofi_score: f64,
    #[serde(default)]
    pub arb_volume_usd: f64,
    #[serde(default)]
    pub whale_net_flow_usd: f64,
    #[serde(default)]
    pub whale_swaps: usize,
    #[serde(default)]
    pub sweep_count: usize,
    #[serde(default)]
    pub sandwich_count: usize,
    pub sparkline: Vec<Option<f64>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub card_ohlcv: Vec<OhlcvCandle>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TradeTapeItem {
    pub event_key: String,
    pub signature: String,
    pub instruction_path: String,
    pub event_ordinal: i64,
    pub slot: i64,
    pub block_time: i64,
    pub pool_pubkey: String,
    pub venue: String,
    pub mint_in: String,
    pub mint_out: String,
    pub symbol_in: String,
    pub symbol_out: String,
    pub raw_amount_in: String,
    pub raw_amount_out: String,
    pub decimals_in: u8,
    pub decimals_out: u8,
    pub ui_amount_in: f64,
    pub ui_amount_out: f64,
    pub usd_amount: Option<f64>,
    pub is_priced: bool,
    pub quote_mint: Option<String>,
    pub variant: String,
    pub trader_wallet: Option<String>,
    #[serde(default)]
    pub is_arb: bool,
    #[serde(default)]
    pub is_whale: bool,
    #[serde(default)]
    pub is_sweep: bool,
    #[serde(default)]
    pub is_sandwich: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OhlcvCandle {
    pub time: i64,
    pub open: f64,
    pub high: f64,
    pub low: f64,
    pub close: f64,
    pub volume_usd: f64,
    pub swaps: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PoolContribution {
    pub pool_pubkey: String,
    pub venue: String,
    pub token_x_mint: String,
    pub token_y_mint: String,
    pub pair_label: String,
    pub bin_step: Option<i64>,
    pub liquidity_usd: Option<f64>,
    pub swaps: usize,
    pub volume_usd: f64,
    pub buy_usd: f64,
    pub sell_usd: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TokenDetailPayload {
    pub mint: String,
    pub symbol: String,
    pub name: String,
    pub category: String,
    pub window: TimeWindow,
    pub as_of: i64,
    pub price_usd: Option<f64>,
    pub return_pct: Option<f64>,
    pub vwap_usd: Option<f64>,
    #[serde(default)]
    pub directional_cvd_usd: f64,
    #[serde(default)]
    pub ofi_score: f64,
    #[serde(default)]
    pub arb_volume_usd: f64,
    #[serde(default)]
    pub whale_net_flow_usd: f64,
    #[serde(default)]
    pub sweep_count: usize,
    #[serde(default)]
    pub sandwich_count: usize,
    pub buy_usd: f64,
    pub sell_usd: f64,
    pub volume_usd: f64,
    pub net_flow_usd: f64,
    pub swaps_count: usize,
    pub unique_signatures_count: usize,
    pub distinct_traders_count: usize,
    pub liquidity_usd: Option<f64>,
    pub reference_pool: Option<String>,
    pub ohlcv: Vec<OhlcvCandle>,
    pub pool_contributions: Vec<PoolContribution>,
    pub recent_swaps: Vec<TradeTapeItem>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct IngestTelemetry {
    pub ws_connected: bool,
    pub backfill_complete: bool,
    pub coverage_status: CompletenessStatus,
    pub coverage_start_time: i64,
    pub last_covered_slot: i64,
    pub last_covered_block_time: i64,
    pub pending_count: i64,
    pub queue_age_ms: u64,
    pub rpc_throttles: u64,
    pub rpc_requests: u64,
    pub rpc_failures: u64,
    pub unknown_variants_count: i64,
    pub swaps_retained: usize,
    pub pools_known: usize,
    pub mints_known: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SnapshotPayload {
    pub schema_version: u32,
    #[serde(default)]
    pub market: Market,
    pub subscription_id: String,
    pub seq: u64,
    pub window: TimeWindow,
    pub ranking: RankingMode,
    pub as_of: i64,
    pub coverage_start: Option<i64>,
    pub venue: &'static str,
    pub program_id: &'static str,
    pub decoder_commit: &'static str,
    pub idl_version: &'static str,
    pub damm_v2_program_id: &'static str,
    pub damm_v2_idl_version: &'static str,
    pub completeness: CompletenessStatus,
    pub priced_fraction: f64,
    pub venue_volume_usd: f64,
    pub venue_buy_share: Option<f64>,
    pub total_executions: usize,
    pub unique_signatures: usize,
    pub thresholds: ThresholdsInfo,
    pub breadth: BreadthInfo,
    pub groups: Vec<GroupMetric>,
    pub pulse_points: Vec<Option<f64>>,
    pub rows: Vec<TokenRow>,
    pub cards: Vec<TokenRow>,
    pub search_universe: Vec<TokenRow>,
    pub tape: Vec<TradeTapeItem>,
    pub telemetry: IngestTelemetry,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminMarketRow {
    pub id: &'static str,
    pub label: &'static str,
    pub program_count: usize,
    pub executions: usize,
    pub unique_signatures: usize,
    pub priced_executions: usize,
    pub priced_fraction: f64,
    pub volume_usd: f64,
    pub active_tokens: usize,
}
