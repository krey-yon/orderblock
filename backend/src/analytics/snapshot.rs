use super::{
    AnalyticsEngine, BreadthInfo, GroupMetric, IngestTelemetry, OhlcvCandle, RankingMode,
    SCHEMA_VERSION, SnapshotPayload, ThresholdsInfo, TimeWindow, TokenRow, TradeTapeItem,
    build_tape_item, short_mint,
};
use crate::db::SwapRow;
use crate::decoder::damm_v2::{DAMM_V2_IDL_REVISION, DAMM_V2_PROGRAM_ID};
use crate::decoder::dlmm::{DLMM_IDL_VERSION, DLMM_PROGRAM_ID, DLMM_SDK_COMMIT};
use crate::pricing::{is_quote_mint, quote_symbol};
use crate::venues::Market;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

pub(crate) struct RankedSnapshot {
    payload: SnapshotPayload,
    rows: Vec<TokenRow>,
}

fn contains_ascii_case_insensitive(haystack: &str, needle_lower: &str) -> bool {
    if needle_lower.is_empty() {
        return true;
    }
    let haystack = haystack.as_bytes();
    let needle = needle_lower.as_bytes();
    if needle.len() > haystack.len() {
        return false;
    }
    haystack
        .windows(needle.len())
        .any(|window| window.eq_ignore_ascii_case(needle))
}

impl RankedSnapshot {
    pub(super) fn detail_row(&self, mint: &str) -> Option<&TokenRow> {
        self.rows.iter().find(|row| row.mint == mint)
    }

    pub(crate) fn project(&self, subscription_id: &str, search: Option<&str>) -> SnapshotPayload {
        let mut payload = self.payload.clone();
        payload.subscription_id = subscription_id.to_owned();

        let search = search.unwrap_or_default().trim().to_ascii_lowercase();
        payload.search_universe = self
            .rows
            .iter()
            .filter(|row| {
                search.is_empty()
                    || contains_ascii_case_insensitive(&row.mint, &search)
                    || contains_ascii_case_insensitive(&row.symbol, &search)
                    || contains_ascii_case_insensitive(&row.name, &search)
            })
            .take(210)
            .cloned()
            .collect();
        payload
    }
}

#[derive(Clone)]
pub(crate) struct PoolLite {
    pub venue: String,
    pub token_x_mint: String,
    pub token_y_mint: String,
    pub bin_step: i64,
    pub liquidity_usd: Option<f64>,
}

#[derive(Clone)]
pub(crate) struct MintLite {
    pub decimals: u8,
    pub symbol: Option<String>,
    pub name: Option<String>,
    pub category: Option<String>,
    pub liquidity_usd: Option<f64>,
}

pub(crate) struct CapturedSwaps {
    swaps: Vec<Arc<SwapRow>>,
    baseline_len: usize,
    tape_swaps: Vec<Arc<SwapRow>>,
    as_of: i64,
    seq: u64,
    telemetry: IngestTelemetry,
    min_liquidity_usd: f64,
    min_swaps_window: usize,
    quote_freshness_secs: i64,
    baseline_freshness_secs: i64,
}

pub(crate) struct SnapshotInput {
    pub(super) swaps: Vec<Arc<SwapRow>>,
    pub(super) baseline_len: usize,
    tape_swaps: Vec<Arc<SwapRow>>,
    pub(super) pools: HashMap<String, PoolLite>,
    pub(super) mints: HashMap<String, MintLite>,
    pub(super) as_of: i64,
    pub(super) seq: u64,
    telemetry: IngestTelemetry,
    min_liquidity_usd: f64,
    min_swaps_window: usize,
    quote_freshness_secs: i64,
    baseline_freshness_secs: i64,
}

/// Copy the contiguous baseline+window swap range out of the engine's sorted deque under a
/// short read lock. Expensive metric computation happens afterward on owned `Arc` handles.
pub(crate) fn capture_swaps(
    engine: &AnalyticsEngine,
    market: Market,
    window: TimeWindow,
) -> CapturedSwaps {
    let as_of = engine.as_of_watermark();
    let cutoff = as_of - window.secs();
    let baseline_floor = cutoff - engine.baseline_freshness_secs;
    let baseline_idx = engine
        .swaps
        .partition_point(|swap| swap.block_time < baseline_floor);
    let cutoff_idx = engine
        .swaps
        .partition_point(|swap| swap.block_time <= cutoff);
    let as_of_idx = engine
        .swaps
        .partition_point(|swap| swap.block_time <= as_of);
    let window_start = cutoff_idx.max(baseline_idx);
    let end = as_of_idx.max(window_start);
    let baseline_len = window_start - baseline_idx;
    let swaps: Vec<Arc<SwapRow>> = engine.swaps.range(baseline_idx..end).cloned().collect();
    let tape_swaps: Vec<Arc<SwapRow>> = engine
        .swaps
        .iter()
        .rev()
        .filter(|swap| market.includes(&swap.venue))
        .take(40)
        .cloned()
        .collect();
    CapturedSwaps {
        swaps,
        baseline_len,
        tape_swaps,
        as_of,
        seq: engine.seq,
        telemetry: engine.telemetry.clone(),
        min_liquidity_usd: engine.min_liquidity_usd,
        min_swaps_window: engine.min_swaps_window,
        quote_freshness_secs: engine.quote_freshness_secs,
        baseline_freshness_secs: engine.baseline_freshness_secs,
    }
}

pub(crate) fn collect_keys(captured: &CapturedSwaps) -> (HashSet<&str>, HashSet<&str>) {
    let mut pool_keys = HashSet::new();
    let mut mint_keys = HashSet::new();
    for swap in &captured.swaps[captured.baseline_len..] {
        pool_keys.insert(swap.pool_pubkey.as_str());
        mint_keys.insert(swap.mint_in.as_str());
        mint_keys.insert(swap.mint_out.as_str());
    }
    for swap in &captured.tape_swaps {
        mint_keys.insert(swap.mint_in.as_str());
        mint_keys.insert(swap.mint_out.as_str());
    }
    (pool_keys, mint_keys)
}

pub(crate) fn capture_catalog(
    engine: &AnalyticsEngine,
    pool_keys: &HashSet<&str>,
    mint_keys: &HashSet<&str>,
) -> (HashMap<String, PoolLite>, HashMap<String, MintLite>) {
    let mut pools = HashMap::with_capacity(pool_keys.len());
    for key in pool_keys {
        if let Some(pool) = engine.pools.get(*key) {
            pools.insert(
                (*key).to_string(),
                PoolLite {
                    venue: pool.venue.clone(),
                    token_x_mint: pool.token_x_mint.clone(),
                    token_y_mint: pool.token_y_mint.clone(),
                    bin_step: pool.bin_step,
                    liquidity_usd: pool.liquidity_usd,
                },
            );
        }
    }
    let mut mints = HashMap::with_capacity(mint_keys.len());
    for key in mint_keys {
        if let Some(mint) = engine.mints.get(*key) {
            mints.insert(
                (*key).to_string(),
                MintLite {
                    decimals: mint.decimals,
                    symbol: mint.symbol.clone(),
                    name: mint.name.clone(),
                    category: mint.category.clone(),
                    liquidity_usd: mint.liquidity_usd,
                },
            );
        }
    }
    (pools, mints)
}

impl SnapshotInput {
    pub(crate) fn from_captured(
        captured: CapturedSwaps,
        pools: HashMap<String, PoolLite>,
        mints: HashMap<String, MintLite>,
    ) -> Self {
        Self {
            swaps: captured.swaps,
            baseline_len: captured.baseline_len,
            tape_swaps: captured.tape_swaps,
            pools,
            mints,
            as_of: captured.as_of,
            seq: captured.seq,
            telemetry: captured.telemetry,
            min_liquidity_usd: captured.min_liquidity_usd,
            min_swaps_window: captured.min_swaps_window,
            quote_freshness_secs: captured.quote_freshness_secs,
            baseline_freshness_secs: captured.baseline_freshness_secs,
        }
    }

    pub(super) fn from_engine(
        engine: &AnalyticsEngine,
        market: Market,
        window: TimeWindow,
    ) -> Self {
        let captured = capture_swaps(engine, market, window);
        let (pools, mints) = {
            let (pool_keys, mint_keys) = collect_keys(&captured);
            capture_catalog(engine, &pool_keys, &mint_keys)
        };
        Self::from_captured(captured, pools, mints)
    }

    pub(super) fn window_swaps(&self) -> &[Arc<SwapRow>] {
        &self.swaps[self.baseline_len..]
    }

    pub(super) fn mint_decimals(&self, mint: &str, fallback: u8) -> u8 {
        self.mints.get(mint).map(|m| m.decimals).unwrap_or(fallback)
    }

    pub(super) fn display_symbol(&self, mint: &str) -> String {
        if let Some(sym) = quote_symbol(mint) {
            return sym.to_string();
        }
        self.mints
            .get(mint)
            .and_then(|m| m.symbol.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| short_mint(mint))
    }

    pub(super) fn display_name(&self, mint: &str) -> String {
        self.mints
            .get(mint)
            .and_then(|m| m.name.clone())
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| short_mint(mint))
    }

    pub(super) fn display_category(&self, mint: &str, best_quote: Option<&str>) -> String {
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

    pub(super) fn to_tape_item_with_flags(
        &self,
        swap: &SwapRow,
        flags: super::microstructure::SwapFlowFlags,
    ) -> TradeTapeItem {
        build_tape_item(
            swap,
            flags,
            self.display_symbol(&swap.mint_in),
            self.display_symbol(&swap.mint_out),
        )
    }

    fn to_tape_item(&self, swap: &SwapRow) -> TradeTapeItem {
        let flags = super::microstructure::SwapFlowFlags {
            is_whale: swap.is_priced
                && swap
                    .usd_amount
                    .is_some_and(|u| u >= super::microstructure::WHALE_MIN_USD),
            ..Default::default()
        };
        self.to_tape_item_with_flags(swap, flags)
    }

    pub(crate) fn rank_snapshot(
        &self,
        market: Market,
        window: TimeWindow,
        ranking: RankingMode,
    ) -> RankedSnapshot {
        let as_of = self.as_of;
        let cutoff = as_of - window.secs();

        // Accumulate per-token and per-pool window metrics.
        #[derive(Default)]
        struct TokenAcc<'a> {
            buy_usd: f64,
            sell_usd: f64,
            dir_buy_usd: f64,
            dir_sell_usd: f64,
            arb_volume_usd: f64,
            whale_net_flow_usd: f64,
            whale_swaps: usize,
            sweep_sigs: HashSet<&'a str>,
            sandwich_sigs: HashSet<&'a str>,
            swaps: usize,
            unpriced_swaps: usize,
            sigs: HashSet<&'a str>,
            quote_counts: HashMap<&'a str, f64>,
            pool_vols: HashMap<&'a str, f64>,
            last_pool_price: HashMap<&'a str, f64>,
            venues: HashSet<&'a str>,
            priced_usd_sum: f64,
            priced_token_qty: f64,
            price_samples: Vec<PriceSample<'a>>,
        }

        #[derive(Clone, Copy)]
        struct PriceSample<'a> {
            pool: &'a str,
            block_time: i64,
            price: f64,
        }

        let mut token_map: HashMap<&str, TokenAcc<'_>> = HashMap::new();
        let mut venue_volume_usd = 0.0_f64;
        let mut total_executions = 0_usize;
        let mut priced_executions = 0_usize;
        let mut unique_sigs: HashSet<&str> = HashSet::new();
        let mut non_quote_buy_usd = 0.0_f64;
        let mut non_quote_total_usd = 0.0_f64;

        // Track pre-cutoff observations (within baseline_freshness_secs) per (mint, pool) for price baseline.
        let mut pre_cutoff_obs: HashMap<(&str, &str), (i64, f64)> = HashMap::new();
        for swap in &self.swaps[..self.baseline_len] {
            if !swap.is_priced || !market.includes(&swap.venue) {
                continue;
            }
            if let Some(p_in) = AnalyticsEngine::swap_token_price_usd(swap, &swap.mint_in) {
                pre_cutoff_obs.insert(
                    (swap.mint_in.as_str(), swap.pool_pubkey.as_str()),
                    (swap.block_time, p_in),
                );
            }
            if let Some(p_out) = AnalyticsEngine::swap_token_price_usd(swap, &swap.mint_out) {
                pre_cutoff_obs.insert(
                    (swap.mint_out.as_str(), swap.pool_pubkey.as_str()),
                    (swap.block_time, p_out),
                );
            }
        }

        let window_swaps: Vec<&SwapRow> = self
            .window_swaps()
            .iter()
            .filter(|swap| market.includes(&swap.venue))
            .map(|swap| swap.as_ref())
            .collect();

        let flow_flags = super::microstructure::classify_swaps(&window_swaps);

        for &swap in &window_swaps {
            let flags = flow_flags
                .get(&(
                    swap.signature.as_str(),
                    swap.instruction_path.as_str(),
                    swap.event_ordinal,
                ))
                .copied()
                .unwrap_or_default();

            // Strictly in (cutoff, as_of].
            total_executions += 1;
            unique_sigs.insert(swap.signature.as_str());

            if swap.is_priced
                && let Some(usd) = swap.usd_amount
            {
                priced_executions += 1;
                venue_volume_usd += usd;

                let in_is_quote = is_quote_mint(&swap.mint_in);
                let out_is_quote = is_quote_mint(&swap.mint_out);
                // Token-vs-quote universe excludes ambiguous quote/quote pairs (e.g. USDC/SOL).
                if in_is_quote != out_is_quote {
                    non_quote_total_usd += usd;
                    if in_is_quote && !out_is_quote {
                        // Quote into pool, non-quote token out of pool => buy of token.
                        non_quote_buy_usd += usd;
                    }
                }
            }

            // Sell leg: mint_in enters pool.
            {
                let acc = token_map.entry(swap.mint_in.as_str()).or_default();
                acc.swaps += 1;
                acc.sigs.insert(swap.signature.as_str());
                acc.venues.insert(swap.venue.as_str());
                if flags.is_sweep {
                    acc.sweep_sigs.insert(swap.signature.as_str());
                }
                if flags.is_sandwich {
                    acc.sandwich_sigs.insert(swap.signature.as_str());
                }
                if flags.is_whale {
                    acc.whale_swaps += 1;
                }
                if swap.is_priced
                    && let Some(usd) = swap.usd_amount
                {
                    acc.sell_usd += usd;
                    if flags.is_arb {
                        acc.arb_volume_usd += usd;
                    } else {
                        acc.dir_sell_usd += usd;
                    }
                    if flags.is_whale {
                        acc.whale_net_flow_usd -= usd;
                    }
                    acc.priced_usd_sum += usd;
                    acc.priced_token_qty +=
                        AnalyticsEngine::swap_ui_qty(&swap.raw_amount_in, swap.decimals_in);
                    *acc.pool_vols
                        .entry(swap.pool_pubkey.as_str())
                        .or_insert(0.0) += usd;
                    if let Some(p) = AnalyticsEngine::swap_token_price_usd(swap, &swap.mint_in) {
                        acc.last_pool_price.insert(swap.pool_pubkey.as_str(), p);
                        acc.price_samples.push(PriceSample {
                            pool: swap.pool_pubkey.as_str(),
                            block_time: swap.block_time,
                            price: p,
                        });
                    }
                    if let Some(qm) = swap.quote_mint.as_deref()
                        && qm != swap.mint_in
                    {
                        *acc.quote_counts.entry(qm).or_insert(0.0) += usd;
                    }
                } else {
                    acc.unpriced_swaps += 1;
                }
            }

            // Buy leg: mint_out leaves pool.
            {
                let acc = token_map.entry(swap.mint_out.as_str()).or_default();
                acc.swaps += 1;
                acc.sigs.insert(swap.signature.as_str());
                acc.venues.insert(swap.venue.as_str());
                if flags.is_sweep {
                    acc.sweep_sigs.insert(swap.signature.as_str());
                }
                if flags.is_sandwich {
                    acc.sandwich_sigs.insert(swap.signature.as_str());
                }
                if flags.is_whale {
                    acc.whale_swaps += 1;
                }
                if swap.is_priced
                    && let Some(usd) = swap.usd_amount
                {
                    acc.buy_usd += usd;
                    if flags.is_arb {
                        acc.arb_volume_usd += usd;
                    } else {
                        acc.dir_buy_usd += usd;
                    }
                    if flags.is_whale {
                        acc.whale_net_flow_usd += usd;
                    }
                    acc.priced_usd_sum += usd;
                    acc.priced_token_qty +=
                        AnalyticsEngine::swap_ui_qty(&swap.raw_amount_out, swap.decimals_out);
                    *acc.pool_vols
                        .entry(swap.pool_pubkey.as_str())
                        .or_insert(0.0) += usd;
                    if let Some(p) = AnalyticsEngine::swap_token_price_usd(swap, &swap.mint_out) {
                        acc.last_pool_price.insert(swap.pool_pubkey.as_str(), p);
                        acc.price_samples.push(PriceSample {
                            pool: swap.pool_pubkey.as_str(),
                            block_time: swap.block_time,
                            price: p,
                        });
                    }
                    if let Some(qm) = swap.quote_mint.as_deref()
                        && qm != swap.mint_out
                    {
                        *acc.quote_counts.entry(qm).or_insert(0.0) += usd;
                    }
                } else {
                    acc.unpriced_swaps += 1;
                }
            }
        }

        let mut rows: Vec<TokenRow> = Vec::with_capacity(token_map.len());
        let mut advancing = 0_usize;
        let mut declining = 0_usize;
        let mut unchanged = 0_usize;
        let mut eligible_count = 0_usize;
        let mut excluded_count = 0_usize;

        for (mint, acc) in token_map {
            let decimals = self.mint_decimals(mint, 6);
            let best_quote = acc
                .quote_counts
                .iter()
                .max_by(|a, b| a.1.total_cmp(b.1).then_with(|| a.0.cmp(b.0)))
                .map(|(q, _)| (*q).to_string());

            let pool_price_samples: Vec<(&str, f64, f64)> = acc
                .pool_vols
                .iter()
                .filter_map(|(&pool, &vol)| {
                    acc.last_pool_price
                        .get(pool)
                        .copied()
                        .map(|p| (pool, p, vol))
                })
                .collect();
            let quarantined = super::microstructure::quarantined_pools(&pool_price_samples);

            // Deterministic reference pool tie-break: prefer healthy non-quarantined pools,
            // then (liquidity_usd, window_volume_usd, lexical pubkey).
            let has_healthy_pool = acc.pool_vols.keys().any(|p| !quarantined.contains(*p));
            let reference_pool = acc
                .pool_vols
                .iter()
                .filter(|(p, _)| !has_healthy_pool || !quarantined.contains(**p))
                .max_by(|(pa, va), (pb, vb)| {
                    let la = self
                        .pools
                        .get(**pa)
                        .and_then(|p| p.liquidity_usd)
                        .unwrap_or(0.0);
                    let lb = self
                        .pools
                        .get(**pb)
                        .and_then(|p| p.liquidity_usd)
                        .unwrap_or(0.0);
                    la.total_cmp(&lb)
                        .then_with(|| va.total_cmp(vb))
                        .then_with(|| pb.cmp(pa))
                })
                .map(|(p, _)| (*p).to_string());

            let pool_liq_sum: Option<f64> = {
                let mut sum = 0.0;
                let mut any = false;
                for pkey in acc.pool_vols.keys() {
                    if has_healthy_pool && quarantined.contains(*pkey) {
                        continue;
                    }
                    if let Some(liq) = self.pools.get(*pkey).and_then(|p| p.liquidity_usd) {
                        sum += liq;
                        any = true;
                    }
                }
                if any {
                    Some(sum)
                } else {
                    self.mints.get(mint).and_then(|m| m.liquidity_usd)
                }
            };

            let (price_usd, baseline_price_usd, return_pct, sparkline) =
                if let Some(ref ref_pool) = reference_pool {
                    let end_obs = acc
                        .price_samples
                        .iter()
                        .rev()
                        .filter(|s| s.pool == ref_pool.as_str())
                        .find_map(|s| {
                            if as_of - s.block_time <= self.baseline_freshness_secs {
                                Some((s.block_time, s.price))
                            } else {
                                None
                            }
                        });

                    let pre_obs = pre_cutoff_obs
                        .get(&(mint, ref_pool.as_str()))
                        .copied()
                        .filter(|(ts, _)| cutoff - *ts <= self.baseline_freshness_secs);

                    let (cur_p, base_p, ret) = match (end_obs, pre_obs) {
                        (Some((_, cp)), Some((_, bp))) if bp > 0.0 => {
                            (Some(cp), Some(bp), Some(100.0 * (cp / bp - 1.0)))
                        }
                        (Some((_, cp)), _) => (Some(cp), pre_obs.map(|(_, bp)| bp), None),
                        _ => (None, pre_obs.map(|(_, bp)| bp), None),
                    };

                    // Build 20-bucket sparkline from reference pool executions in (cutoff, as_of].
                    let mut buckets: Vec<Option<f64>> = vec![None; 20];
                    let span = (as_of - cutoff).max(1) as f64;
                    for sample in &acc.price_samples {
                        if sample.pool == ref_pool.as_str() {
                            let idx = (((sample.block_time - cutoff) as f64 / span) * 20.0)
                                .floor()
                                .clamp(0.0, 19.0) as usize;
                            buckets[idx] = Some(sample.price);
                        }
                    }

                    (cur_p, base_p, ret, buckets)
                } else {
                    (None, None, None, vec![None; 20])
                };

            let mut venues: Vec<String> = acc.venues.iter().map(|v| (*v).to_string()).collect();
            venues.sort();
            let vwap_usd = if acc.priced_token_qty > 0.0 {
                Some(acc.priced_usd_sum / acc.priced_token_qty)
            } else {
                None
            };

            let volume_usd = acc.buy_usd + acc.sell_usd;
            let net_flow_usd = acc.buy_usd - acc.sell_usd;
            let dir_total = acc.dir_buy_usd + acc.dir_sell_usd;
            let directional_cvd_usd = acc.dir_buy_usd - acc.dir_sell_usd;
            let ofi_score = if dir_total > 0.0 {
                (directional_cvd_usd / dir_total).clamp(-1.0, 1.0)
            } else {
                0.0
            };

            let meets_liq = pool_liq_sum.is_some_and(|l| l >= self.min_liquidity_usd);
            let meets_swaps = acc.swaps >= self.min_swaps_window;
            let eligible = !is_quote_mint(mint) && meets_liq && meets_swaps;

            if !is_quote_mint(mint) {
                if eligible {
                    eligible_count += 1;
                    match return_pct {
                        Some(r) if r > 0.0001 => advancing += 1,
                        Some(r) if r < -0.0001 => declining += 1,
                        Some(_) => unchanged += 1,
                        None => {}
                    }
                } else {
                    excluded_count += 1;
                }
            }

            rows.push(TokenRow {
                rank: 0,
                mint: mint.to_string(),
                symbol: self.display_symbol(mint),
                name: self.display_name(mint),
                category: self.display_category(mint, best_quote.as_deref()),
                quote_mint: best_quote.clone(),
                quote_symbol: best_quote
                    .as_deref()
                    .and_then(quote_symbol)
                    .map(str::to_string),
                decimals,
                price_usd,
                baseline_price_usd,
                return_pct,
                buy_usd: acc.buy_usd,
                sell_usd: acc.sell_usd,
                volume_usd,
                net_flow_usd,
                swaps: acc.swaps,
                unique_signatures: acc.sigs.len(),
                unpriced_swaps: acc.unpriced_swaps,
                liquidity_usd: pool_liq_sum,
                reference_pool,
                eligible,
                venues,
                vwap_usd,
                directional_cvd_usd,
                ofi_score,
                arb_volume_usd: acc.arb_volume_usd,
                whale_net_flow_usd: acc.whale_net_flow_usd,
                whale_swaps: acc.whale_swaps,
                sweep_count: acc.sweep_sigs.len(),
                sandwich_count: acc.sandwich_sigs.len(),
                sparkline,
                card_ohlcv: Vec::new(),
            });
        }

        // Rank tokens according to requested RankingMode (eligible non-quote first, then active fallback).
        rows.sort_by(|a, b| {
            let a_non_quote = !is_quote_mint(&a.mint);
            let b_non_quote = !is_quote_mint(&b.mint);
            b.eligible
                .cmp(&a.eligible)
                .then_with(|| b_non_quote.cmp(&a_non_quote))
                .then_with(|| match ranking {
                    RankingMode::Gainers => b
                        .return_pct
                        .unwrap_or(f64::NEG_INFINITY)
                        .total_cmp(&a.return_pct.unwrap_or(f64::NEG_INFINITY))
                        .then_with(|| b.volume_usd.total_cmp(&a.volume_usd)),
                    RankingMode::Losers => a
                        .return_pct
                        .unwrap_or(f64::INFINITY)
                        .total_cmp(&b.return_pct.unwrap_or(f64::INFINITY))
                        .then_with(|| b.volume_usd.total_cmp(&a.volume_usd)),
                    RankingMode::MostTraded => b
                        .volume_usd
                        .total_cmp(&a.volume_usd)
                        .then_with(|| b.swaps.cmp(&a.swaps)),
                    RankingMode::TopSellers => b
                        .sell_usd
                        .total_cmp(&a.sell_usd)
                        .then_with(|| b.volume_usd.total_cmp(&a.volume_usd)),
                })
                .then_with(|| a.mint.cmp(&b.mint))
        });

        for (i, row) in rows.iter_mut().enumerate() {
            row.rank = i + 1;
        }

        // Group breakdown (verified category / quote-mint groups + Unclassified).
        let mut group_acc: HashMap<String, (f64, f64, usize, usize, f64)> = HashMap::new();
        for row in &rows {
            if is_quote_mint(&row.mint) {
                continue;
            }
            let entry = group_acc
                .entry(row.category.clone())
                .or_insert((0.0, 0.0, 0, 0, 0.0));
            entry.4 += row.volume_usd;
            if row.eligible {
                entry.3 += 1;
                if let Some(r) = row.return_pct {
                    entry.0 += r * row.volume_usd.max(1.0);
                    entry.1 += row.volume_usd.max(1.0);
                    if r > 0.0001 {
                        entry.2 += 1;
                    }
                }
            }
        }

        let mut groups: Vec<GroupMetric> = group_acc
            .into_iter()
            .map(|(label, (ret_sum, wt_sum, adv, elig, vol))| GroupMetric {
                id: label.clone(),
                label,
                benchmark: "Equal/Vol-Wt USD".to_string(),
                return_pct: if wt_sum > 0.0 {
                    Some(ret_sum / wt_sum)
                } else {
                    None
                },
                advancing: adv,
                eligible: elig,
                volume_usd: vol,
            })
            .collect();
        groups.sort_by(|a, b| b.volume_usd.total_cmp(&a.volume_usd));
        groups.truncate(21);

        let pulse_points: Vec<Option<f64>> = rows
            .iter()
            .filter(|r| !is_quote_mint(&r.mint))
            .take(210)
            .map(|r| r.return_pct)
            .collect();

        let top_tiles: Vec<TokenRow> = rows.iter().take(40).cloned().collect();

        // Build balanced featured cards: up to 3 bullish + up to 3 bearish, filling remaining up to 6.
        let mut bull_card_idx: Vec<usize> = Vec::with_capacity(3);
        let mut bear_card_idx: Vec<usize> = Vec::with_capacity(3);
        let mut used_card_idx: HashSet<usize> = HashSet::with_capacity(6);
        for (i, r) in rows.iter().enumerate() {
            if is_quote_mint(&r.mint) {
                continue;
            }
            let is_bull = r.return_pct.unwrap_or(r.net_flow_usd) >= 0.0;
            if is_bull && bull_card_idx.len() < 3 {
                bull_card_idx.push(i);
                used_card_idx.insert(i);
            } else if !is_bull && bear_card_idx.len() < 3 {
                bear_card_idx.push(i);
                used_card_idx.insert(i);
            }
            if bull_card_idx.len() == 3 && bear_card_idx.len() == 3 {
                break;
            }
        }
        let mut ordered_card_idx: Vec<usize> = Vec::with_capacity(6);
        ordered_card_idx.extend_from_slice(&bull_card_idx);
        ordered_card_idx.extend_from_slice(&bear_card_idx);
        if ordered_card_idx.len() < 6 {
            for (i, _) in rows.iter().enumerate() {
                if !used_card_idx.contains(&i) {
                    ordered_card_idx.push(i);
                    used_card_idx.insert(i);
                    if ordered_card_idx.len() == 6 {
                        break;
                    }
                }
            }
        }

        let mut cards: Vec<TokenRow> = ordered_card_idx
            .into_iter()
            .map(|i| rows[i].clone())
            .collect();

        if !cards.is_empty() {
            let bucket_secs = ((as_of - cutoff) / 24).max(1);
            let card_ref_by_mint: HashMap<&str, Option<&str>> = cards
                .iter()
                .map(|c| (c.mint.as_str(), c.reference_pool.as_deref()))
                .collect();
            let mut card_candles: HashMap<&str, HashMap<i64, OhlcvCandle>> = HashMap::new();

            for swap in self.window_swaps() {
                if !swap.is_priced || !market.includes(&swap.venue) {
                    continue;
                }
                for m in [swap.mint_in.as_str(), swap.mint_out.as_str()] {
                    if let Some(ref_opt) = card_ref_by_mint.get(m)
                        && (*ref_opt).is_none_or(|rp| rp == swap.pool_pubkey)
                        && let Some(p) = AnalyticsEngine::swap_token_price_usd(swap, m)
                    {
                        let usd = swap.usd_amount.unwrap_or(0.0);
                        let c_ts = swap.block_time.div_euclid(bucket_secs) * bucket_secs;
                        card_candles
                            .entry(m)
                            .or_default()
                            .entry(c_ts)
                            .and_modify(|c| {
                                c.high = c.high.max(p);
                                c.low = c.low.min(p);
                                c.close = p;
                                c.volume_usd += usd;
                                c.swaps += 1;
                            })
                            .or_insert(OhlcvCandle {
                                time: c_ts,
                                open: p,
                                high: p,
                                low: p,
                                close: p,
                                volume_usd: usd,
                                swaps: 1,
                            });
                    }
                }
            }

            for card in &mut cards {
                if let Some(map) = card_candles.remove(card.mint.as_str()) {
                    let mut list: Vec<OhlcvCandle> = map.into_values().collect();
                    list.sort_by_key(|c| c.time);
                    if list.len() > 24 {
                        list = list.split_off(list.len() - 24);
                    }
                    card.card_ohlcv = list;
                }
            }
        }

        let tape: Vec<TradeTapeItem> = self
            .tape_swaps
            .iter()
            .map(|swap| {
                if let Some(&flags) = flow_flags.get(&(
                    swap.signature.as_str(),
                    swap.instruction_path.as_str(),
                    swap.event_ordinal,
                )) {
                    self.to_tape_item_with_flags(swap, flags)
                } else {
                    self.to_tape_item(swap)
                }
            })
            .collect();

        let priced_fraction = if total_executions > 0 {
            (priced_executions as f64) / (total_executions as f64)
        } else {
            1.0
        };

        let venue_buy_share = if non_quote_total_usd > 0.0 {
            Some(non_quote_buy_usd / non_quote_total_usd)
        } else {
            None
        };

        let payload = SnapshotPayload {
            schema_version: SCHEMA_VERSION,
            market,
            subscription_id: String::new(),
            seq: self.seq,
            window,
            ranking,
            as_of,
            coverage_start: if self.telemetry.coverage_start_time > 0 {
                Some(self.telemetry.coverage_start_time)
            } else {
                None
            },
            venue: market.label(),
            program_id: match market {
                Market::Venue(program) => program.program_id,
                Market::Meteora => DLMM_PROGRAM_ID,
                Market::Orca => crate::venues::WHIRLPOOL,
                Market::All | Market::Raydium | Market::Saros => "",
            },
            decoder_commit: DLMM_SDK_COMMIT,
            idl_version: DLMM_IDL_VERSION,
            damm_v2_program_id: DAMM_V2_PROGRAM_ID,
            damm_v2_idl_version: DAMM_V2_IDL_REVISION,
            completeness: self.telemetry.coverage_status,
            priced_fraction,
            venue_volume_usd,
            venue_buy_share,
            total_executions,
            unique_signatures: unique_sigs.len(),
            thresholds: ThresholdsInfo {
                min_liquidity_usd: self.min_liquidity_usd,
                min_swaps_window: self.min_swaps_window,
                quote_freshness_secs: self.quote_freshness_secs,
                baseline_freshness_secs: self.baseline_freshness_secs,
            },
            breadth: BreadthInfo {
                advancing,
                declining,
                unchanged,
                eligible: eligible_count,
                excluded: excluded_count,
                total_observed: eligible_count + excluded_count,
            },
            groups,
            pulse_points,
            rows: top_tiles,
            cards,
            search_universe: Vec::new(),
            tape,
            telemetry: self.telemetry.clone(),
        };
        RankedSnapshot { payload, rows }
    }
}

impl AnalyticsEngine {
    pub fn build_snapshot(
        &self,
        window: TimeWindow,
        ranking: RankingMode,
        subscription_id: &str,
        search_query: Option<&str>,
    ) -> SnapshotPayload {
        self.rank_snapshot(Market::default(), window, ranking)
            .project(subscription_id, search_query)
    }

    pub(crate) fn rank_snapshot(
        &self,
        market: Market,
        window: TimeWindow,
        ranking: RankingMode,
    ) -> RankedSnapshot {
        SnapshotInput::from_engine(self, market, window).rank_snapshot(market, window, ranking)
    }
}
