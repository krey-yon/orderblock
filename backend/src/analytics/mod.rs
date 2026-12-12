mod detail;
mod snapshot;
mod types;

pub(crate) use snapshot::RankedSnapshot;
pub use types::*;

use crate::db::{MintRow, PoolRow, SwapRow};
use crate::pricing::quote_symbol;
use std::collections::{HashMap, HashSet, VecDeque};

pub struct AnalyticsEngine {
    pub pools: HashMap<String, PoolRow>,
    pub mints: HashMap<String, MintRow>,
    pub swaps: VecDeque<SwapRow>,
    live_trades: VecDeque<(u64, TradeTapeItem)>,
    seen_keys: HashSet<(String, String, i64)>,
    pub telemetry: IngestTelemetry,
    pub min_liquidity_usd: f64,
    pub min_swaps_window: usize,
    pub quote_freshness_secs: i64,
    pub baseline_freshness_secs: i64,
    pub seq: u64,
    pub now_override: Option<i64>,
}

impl AnalyticsEngine {
    pub fn new(
        min_liquidity_usd: f64,
        min_swaps_window: usize,
        quote_freshness_secs: i64,
        baseline_freshness_secs: i64,
    ) -> Self {
        Self {
            pools: HashMap::new(),
            mints: HashMap::new(),
            swaps: VecDeque::new(),
            seen_keys: HashSet::new(),
            live_trades: VecDeque::new(),
            telemetry: IngestTelemetry {
                ws_connected: false,
                backfill_complete: false,
                coverage_status: CompletenessStatus::Synchronizing,
                coverage_start_time: 0,
                last_covered_slot: 0,
                last_covered_block_time: 0,
                pending_count: 0,
                queue_age_ms: 0,
                rpc_throttles: 0,
                unknown_variants_count: 0,
                swaps_retained: 0,
                pools_known: 0,
                mints_known: 0,
            },
            min_liquidity_usd,
            min_swaps_window,
            quote_freshness_secs,
            baseline_freshness_secs,
            seq: 1,
            now_override: None,
        }
    }

    pub fn ingest_swap(&mut self, swap: SwapRow) -> bool {
        self.insert_swap(swap, true)
    }

    pub(crate) fn insert_swap(&mut self, swap: SwapRow, live: bool) -> bool {
        let key = (
            swap.signature.clone(),
            swap.instruction_path.clone(),
            swap.event_ordinal,
        );
        if !self.seen_keys.insert(key) {
            return false;
        }

        // Snapshot tapes are short. Keep a separate bounded history for WS bursts.
        if live {
            if self.live_trades.len() == 4096 {
                self.live_trades.pop_front();
            }
            self.live_trades.push_back((self.seq + 1, self.to_tape_item(&swap)));
        }

        // Preserve execution order within each transaction.
        fn order(swap: &SwapRow) -> (i64, i64, i64) {
            (swap.block_time, swap.slot, swap.tx_index.unwrap_or(0))
        }
        let key = order(&swap);
        if self.swaps.back().is_none_or(|last| key >= order(last)) {
            self.swaps.push_back(swap);
        } else {
            let position = self
                .swaps
                .partition_point(|existing| order(existing) <= key);
            self.swaps.insert(position, swap);
        }

        self.prune_old_swaps();
        self.telemetry.swaps_retained = self.swaps.len();
        self.seq += 1;
        true
    }

    pub(crate) fn trades_between(
        &self,
        market: crate::venues::Market,
        after: u64,
        through: u64,
    ) -> Vec<TradeTapeItem> {
        let start = self.live_trades.partition_point(|(seq, _)| *seq <= after);
        let end = self.live_trades.partition_point(|(seq, _)| *seq <= through);
        self.live_trades
            .range(start..end)
            .rev()
            .filter(|(_, item)| market.includes(&item.venue))
            .map(|(_, item)| item.clone())
            .collect()
    }

    fn prune_old_swaps(&mut self) {
        let as_of = self.as_of_watermark();
        // Retain 6h + baseline freshness + 15m margin for exact boundary math.
        let keep_since = as_of - (21_600 + self.baseline_freshness_secs + 900);
        while let Some(front) = self.swaps.front() {
            if front.block_time < keep_since {
                let removed = self.swaps.pop_front().unwrap();
                self.seen_keys.remove(&(
                    removed.signature,
                    removed.instruction_path,
                    removed.event_ordinal,
                ));
            } else {
                break;
            }
        }
    }

    pub fn as_of_watermark(&self) -> i64 {
        if let Some(fixed) = self.now_override {
            return fixed;
        }
        let latest_swap = self.swaps.back().map(|s| s.block_time).unwrap_or(0);
        let covered = self.telemetry.last_covered_block_time;
        latest_swap.max(covered)
    }

    fn swaps_in_window(&self, cutoff: i64, as_of: i64) -> impl Iterator<Item = &SwapRow> {
        let start = self.swaps.partition_point(|swap| swap.block_time <= cutoff);
        let end = self.swaps.partition_point(|swap| swap.block_time <= as_of);
        self.swaps.range(start..end)
    }

    fn display_symbol(&self, mint: &str) -> String {
        if let Some(sym) = quote_symbol(mint) {
            return sym.to_string();
        }
        self.mints
            .get(mint)
            .and_then(|m| m.symbol.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| short_mint(mint))
    }

    fn display_name(&self, mint: &str) -> String {
        self.mints
            .get(mint)
            .and_then(|m| m.name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| short_mint(mint))
    }

    fn display_category(&self, mint: &str, best_quote: Option<&str>) -> String {
        if let Some(cat) = self.mints.get(mint).and_then(|m| m.category.as_ref())
            && !cat.trim().is_empty()
        {
            return cat.clone();
        }
        match best_quote.and_then(quote_symbol) {
            Some(q) => format!("Quote: {q}"),
            None => "Unclassified".to_string(),
        }
    }

    fn mint_decimals(&self, mint: &str, fallback: u8) -> u8 {
        self.mints.get(mint).map(|m| m.decimals).unwrap_or(fallback)
    }

    fn swap_ui_qty(raw: &str, decimals: u8) -> f64 {
        let parsed = raw.parse::<u128>().unwrap_or(0);
        (parsed as f64) / 10_f64.powi(i32::from(decimals))
    }

    fn swap_token_price_usd(swap: &SwapRow, token_mint: &str) -> Option<f64> {
        let usd = swap.usd_amount?;
        if !swap.is_priced || usd <= 0.0 {
            return None;
        }
        let qty = if swap.mint_out == token_mint {
            Self::swap_ui_qty(&swap.raw_amount_out, swap.decimals_out)
        } else if swap.mint_in == token_mint {
            Self::swap_ui_qty(&swap.raw_amount_in, swap.decimals_in)
        } else {
            return None;
        };
        if qty > 0.0 { Some(usd / qty) } else { None }
    }

    fn to_tape_item(&self, swap: &SwapRow) -> TradeTapeItem {
        TradeTapeItem {
            event_key: format!(
                "{}:{}:{}",
                swap.signature, swap.instruction_path, swap.event_ordinal
            ),
            signature: swap.signature.clone(),
            instruction_path: swap.instruction_path.clone(),
            event_ordinal: swap.event_ordinal,
            slot: swap.slot,
            block_time: swap.block_time,
            pool_pubkey: swap.pool_pubkey.clone(),
            venue: swap.venue.clone(),
            mint_in: swap.mint_in.clone(),
            mint_out: swap.mint_out.clone(),
            symbol_in: self.display_symbol(&swap.mint_in),
            symbol_out: self.display_symbol(&swap.mint_out),
            raw_amount_in: swap.raw_amount_in.clone(),
            raw_amount_out: swap.raw_amount_out.clone(),
            decimals_in: swap.decimals_in,
            decimals_out: swap.decimals_out,
            ui_amount_in: Self::swap_ui_qty(&swap.raw_amount_in, swap.decimals_in),
            ui_amount_out: Self::swap_ui_qty(&swap.raw_amount_out, swap.decimals_out),
            usd_amount: swap.usd_amount,
            is_priced: swap.is_priced,
            quote_mint: swap.quote_mint.clone(),
            variant: swap.variant.clone(),
            trader_wallet: swap.trader_wallet.clone(),
        }
    }
}

pub fn short_mint(mint: &str) -> String {
    if mint.len() <= 10 {
        return mint.to_string();
    }
    format!("{}..{}", &mint[..4], &mint[mint.len() - 4..])
}
