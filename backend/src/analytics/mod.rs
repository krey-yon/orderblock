mod detail;
mod microstructure;
mod snapshot;
mod types;

pub(crate) use snapshot::{
    RankedSnapshot, SnapshotInput, capture_catalog, capture_swaps, collect_keys,
};
pub use types::*;

use crate::db::{MintRow, PoolRow, SwapRow};
use crate::pricing::quote_symbol;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

pub const LIVE_TRADES_BUFFER_CAPACITY: usize = 16_384;

fn swap_order(swap: &SwapRow) -> (i64, i64, i64) {
    (swap.block_time, swap.slot, swap.tx_index.unwrap_or(0))
}

pub(super) fn build_tape_item(
    swap: &SwapRow,
    flags: microstructure::SwapFlowFlags,
    symbol_in: String,
    symbol_out: String,
) -> TradeTapeItem {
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
        symbol_in,
        symbol_out,
        raw_amount_in: swap.raw_amount_in.clone(),
        raw_amount_out: swap.raw_amount_out.clone(),
        decimals_in: swap.decimals_in,
        decimals_out: swap.decimals_out,
        ui_amount_in: AnalyticsEngine::swap_ui_qty(&swap.raw_amount_in, swap.decimals_in),
        ui_amount_out: AnalyticsEngine::swap_ui_qty(&swap.raw_amount_out, swap.decimals_out),
        usd_amount: swap.usd_amount,
        is_priced: swap.is_priced,
        quote_mint: swap.quote_mint.clone(),
        variant: swap.variant.clone(),
        trader_wallet: swap.trader_wallet.clone(),
        is_arb: flags.is_arb,
        is_whale: flags.is_whale,
        is_sweep: flags.is_sweep,
        is_sandwich: flags.is_sandwich,
    }
}

pub struct AnalyticsEngine {
    pub pools: HashMap<String, PoolRow>,
    pub mints: HashMap<String, MintRow>,
    pub swaps: VecDeque<Arc<SwapRow>>,
    live_trades: VecDeque<(u64, TradeTapeItem)>,
    last_evicted_trade_seq: u64,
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
            last_evicted_trade_seq: 0,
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
                rpc_requests: 0,
                rpc_failures: 0,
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

    fn record_live_trade(&mut self, seq: u64, item: TradeTapeItem) {
        if self.live_trades.len() == LIVE_TRADES_BUFFER_CAPACITY
            && let Some((evicted_seq, _)) = self.live_trades.pop_front()
        {
            self.last_evicted_trade_seq = self.last_evicted_trade_seq.max(evicted_seq);
        }
        self.live_trades.push_back((seq, item));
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

        let next_seq = self.seq + 1;
        if live {
            let item = self.to_tape_item(&swap);
            self.record_live_trade(next_seq, item);
        }

        let arc = Arc::new(swap);
        let key = swap_order(&arc);
        if self.swaps.back().is_none_or(|last| key >= swap_order(last)) {
            self.swaps.push_back(arc);
        } else {
            let position = self
                .swaps
                .partition_point(|existing| swap_order(existing) <= key);
            self.swaps.insert(position, arc);
        }

        self.prune_old_swaps();
        self.telemetry.swaps_retained = self.swaps.len();
        self.seq = next_seq;
        true
    }

    /// Insert a committed batch of swaps and advance `seq` once for the whole batch.
    /// Live trades share the batch sequence so tape delivery stays contiguous with deltas.
    pub(crate) fn insert_swaps_batch<I>(&mut self, swaps: I, live: bool) -> bool
    where
        I: IntoIterator<Item = SwapRow>,
    {
        let mut inserted: Vec<SwapRow> = Vec::new();
        for swap in swaps {
            let key = (
                swap.signature.clone(),
                swap.instruction_path.clone(),
                swap.event_ordinal,
            );
            if self.seen_keys.insert(key) {
                inserted.push(swap);
            }
        }
        if inserted.is_empty() {
            return false;
        }

        inserted.sort_by_key(swap_order);
        let next_seq = self.seq + 1;
        if live {
            let items: Vec<TradeTapeItem> = inserted
                .iter()
                .map(|swap| self.to_tape_item(swap))
                .collect();
            for item in items {
                self.record_live_trade(next_seq, item);
            }
        }

        let first_key = swap_order(&inserted[0]);
        let last_key = swap_order(inserted.last().unwrap());
        let front_key = self.swaps.front().map(|swap| swap_order(swap));
        let back_key = self.swaps.back().map(|swap| swap_order(swap));

        if back_key.is_none_or(|back| first_key >= back) {
            for swap in inserted {
                self.swaps.push_back(Arc::new(swap));
            }
        } else if front_key.is_some_and(|front| last_key < front) {
            for swap in inserted.into_iter().rev() {
                self.swaps.push_front(Arc::new(swap));
            }
        } else {
            for swap in inserted {
                let arc = Arc::new(swap);
                let key = swap_order(&arc);
                if self.swaps.back().is_none_or(|last| key >= swap_order(last)) {
                    self.swaps.push_back(arc);
                } else {
                    let position = self
                        .swaps
                        .partition_point(|existing| swap_order(existing) <= key);
                    self.swaps.insert(position, arc);
                }
            }
        }

        self.prune_old_swaps();
        self.telemetry.swaps_retained = self.swaps.len();
        self.seq = next_seq;
        true
    }

    pub(crate) fn trades_between(
        &self,
        market: crate::venues::Market,
        after: u64,
        through: u64,
    ) -> Option<Vec<TradeTapeItem>> {
        if after < self.last_evicted_trade_seq {
            return None;
        }
        let start = self.live_trades.partition_point(|(seq, _)| *seq <= after);
        let end = self.live_trades.partition_point(|(seq, _)| *seq <= through);
        Some(
            self.live_trades
                .range(start..end)
                .rev()
                .filter(|(_, item)| market.includes(&item.venue))
                .map(|(_, item)| item.clone())
                .collect(),
        )
    }

    fn prune_old_swaps(&mut self) {
        let as_of = self.as_of_watermark();
        // Retain 6h + baseline freshness + 15m margin for exact boundary math.
        let keep_since = as_of - (21_600 + self.baseline_freshness_secs + 900);
        while let Some(front) = self.swaps.front() {
            if front.block_time < keep_since {
                let removed = self.swaps.pop_front().unwrap();
                self.seen_keys.remove(&(
                    removed.signature.clone(),
                    removed.instruction_path.clone(),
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
        self.swaps.range(start..end).map(|swap| swap.as_ref())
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

    pub fn admin_market_summary(&self, window: TimeWindow) -> Vec<AdminMarketRow> {
        use crate::venues::{
            ALL_PROTOCOLS, TRADING_PROGRAMS, program_count_for_protocol, protocol_for_venue,
        };

        #[derive(Default)]
        struct Acc<'a> {
            executions: usize,
            sigs: HashSet<&'a str>,
            priced_executions: usize,
            volume_usd: f64,
            mints: HashSet<&'a str>,
        }

        impl<'a> Acc<'a> {
            fn record(&mut self, swap: &'a SwapRow) {
                self.executions += 1;
                self.sigs.insert(swap.signature.as_str());
                if swap.is_priced
                    && let Some(usd) = swap.usd_amount
                    && usd.is_finite()
                {
                    self.priced_executions += 1;
                    self.volume_usd += usd;
                }
                self.mints.insert(swap.mint_in.as_str());
                self.mints.insert(swap.mint_out.as_str());
            }

            fn into_row(
                self,
                id: &'static str,
                label: &'static str,
                program_count: usize,
            ) -> AdminMarketRow {
                let priced_fraction = if self.executions > 0 {
                    self.priced_executions as f64 / self.executions as f64
                } else {
                    0.0
                };
                AdminMarketRow {
                    id,
                    label,
                    program_count,
                    executions: self.executions,
                    unique_signatures: self.sigs.len(),
                    priced_executions: self.priced_executions,
                    priced_fraction,
                    volume_usd: self.volume_usd,
                    active_tokens: self.mints.len(),
                }
            }
        }

        let as_of = self.as_of_watermark();
        let cutoff = as_of - window.secs();
        let mut total = Acc::default();
        let mut by_proto: Vec<Acc<'_>> = (0..ALL_PROTOCOLS.len()).map(|_| Acc::default()).collect();

        for swap in self.swaps_in_window(cutoff, as_of) {
            total.record(swap);
            if let Some(proto) = protocol_for_venue(&swap.venue)
                && let Some(idx) = ALL_PROTOCOLS.iter().position(|&p| p == proto)
            {
                by_proto[idx].record(swap);
            }
        }

        let mut rows = Vec::with_capacity(1 + ALL_PROTOCOLS.len());
        rows.push(total.into_row("all", "All Markets", TRADING_PROGRAMS.len()));
        for (proto, acc) in ALL_PROTOCOLS.iter().zip(by_proto.into_iter()) {
            rows.push(acc.into_row(
                proto.id(),
                proto.display_name(),
                program_count_for_protocol(*proto),
            ));
        }
        rows
    }

    fn to_tape_item(&self, swap: &SwapRow) -> TradeTapeItem {
        let flags = microstructure::SwapFlowFlags {
            is_whale: swap.is_priced
                && swap
                    .usd_amount
                    .is_some_and(|u| u >= microstructure::WHALE_MIN_USD),
            ..Default::default()
        };
        self.to_tape_item_with_flags(swap, flags)
    }

    pub(super) fn to_tape_item_with_flags(
        &self,
        swap: &SwapRow,
        flags: microstructure::SwapFlowFlags,
    ) -> TradeTapeItem {
        build_tape_item(
            swap,
            flags,
            self.display_symbol(&swap.mint_in),
            self.display_symbol(&swap.mint_out),
        )
    }
}

pub fn short_mint(mint: &str) -> String {
    if mint.len() <= 10 {
        return mint.to_string();
    }
    format!("{}..{}", &mint[..4], &mint[mint.len() - 4..])
}

#[cfg(test)]
mod tape_tests {
    use super::*;

    fn live_swap(idx: usize) -> SwapRow {
        SwapRow {
            cluster: "mainnet-beta".to_string(),
            signature: format!("sig-{idx}"),
            instruction_path: "0".to_string(),
            event_ordinal: 0,
            slot: 100 + idx as i64,
            tx_index: Some(0),
            block_time: 1_700_000_000 + idx as i64,
            pool_pubkey: "pool1".to_string(),
            venue: "dlmm".to_string(),
            trader_wallet: None,
            variant: "swap".to_string(),
            swap_for_y: true,
            mint_in: "mintA".to_string(),
            mint_out: "mintB".to_string(),
            raw_amount_in: "100".to_string(),
            raw_amount_out: "200".to_string(),
            decimals_in: 6,
            decimals_out: 6,
            quote_mint: None,
            usd_amount: Some(10.0),
            quote_price_usd: None,
            quote_source: None,
            quote_age_secs: None,
            is_priced: true,
            fee_raw: "0".to_string(),
            protocol_fee_raw: "0".to_string(),
            fee_bps: "0".to_string(),
            created_at: 1_700_000_000,
        }
    }

    #[test]
    fn detects_live_tape_buffer_overflow_for_lagging_subscribers() {
        let mut engine = AnalyticsEngine::new(5000.0, 2, 900, 1800);
        for i in 0..(LIVE_TRADES_BUFFER_CAPACITY + 50) {
            assert!(engine.insert_swap(live_swap(i), true));
        }
        assert!(engine.last_evicted_trade_seq > 1);
        assert!(
            engine
                .trades_between(crate::venues::Market::All, 1, engine.seq)
                .is_none()
        );
        let recent = engine
            .trades_between(crate::venues::Market::All, engine.seq - 5, engine.seq)
            .expect("within buffer");
        assert_eq!(recent.len(), 5);
    }
}
