use super::{
    AnalyticsEngine, BreadthInfo, GroupMetric, OhlcvCandle, RankingMode, SCHEMA_VERSION,
    SnapshotPayload, ThresholdsInfo, TimeWindow, TokenRow, TradeTapeItem,
};
use crate::db::SwapRow;
use crate::decoder::damm_v2::{DAMM_V2_IDL_REVISION, DAMM_V2_PROGRAM_ID};
use crate::decoder::dlmm::{DLMM_IDL_VERSION, DLMM_PROGRAM_ID, DLMM_SDK_COMMIT};
use crate::pricing::{is_quote_mint, quote_symbol};
use crate::venues::Market;
use std::collections::{HashMap, HashSet};

pub(crate) struct RankedSnapshot {
    payload: SnapshotPayload,
    rows: Vec<TokenRow>,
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
                    || row.mint.to_ascii_lowercase().contains(&search)
                    || row.symbol.to_ascii_lowercase().contains(&search)
                    || row.name.to_ascii_lowercase().contains(&search)
            })
            .take(210)
            .cloned()
            .collect();
        payload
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
        let as_of = self.as_of_watermark();
        let cutoff = as_of - window.secs();

        // Accumulate per-token and per-pool window metrics.
        #[derive(Default)]
        struct TokenAcc<'a> {
            buy_usd: f64,
            sell_usd: f64,
            swaps: usize,
            unpriced_swaps: usize,
            sigs: HashSet<&'a str>,
            quote_counts: HashMap<&'a str, f64>,
            pool_vols: HashMap<&'a str, f64>,
            venues: HashSet<&'a str>,
            priced_usd_sum: f64,
            priced_token_qty: f64,
            all_swaps: Vec<&'a SwapRow>,
        }

        let mut token_map: HashMap<&str, TokenAcc<'_>> = HashMap::new();
        let mut venue_volume_usd = 0.0_f64;
        let mut total_executions = 0_usize;
        let mut priced_executions = 0_usize;
        let mut unique_sigs: HashSet<&str> = HashSet::new();
        let mut non_quote_buy_usd = 0.0_f64;
        let mut non_quote_total_usd = 0.0_f64;

        // Track pre-cutoff observations (within baseline_freshness_secs) per (mint, pool) for price baseline.
        let baseline_floor = cutoff - self.baseline_freshness_secs;
        // (mint, pool) -> last observation <= cutoff
        let mut pre_cutoff_obs: HashMap<(&str, &str), (i64, f64)> = HashMap::new();
        // mint -> earliest block_time observed in retained history
        let mut first_seen_mint: HashMap<&str, i64> = HashMap::new();

        for swap in &self.swaps {
            if swap.block_time > as_of || !market.includes(&swap.venue) {
                continue;
            }
            first_seen_mint
                .entry(swap.mint_in.as_str())
                .and_modify(|t| *t = (*t).min(swap.block_time))
                .or_insert(swap.block_time);
            first_seen_mint
                .entry(swap.mint_out.as_str())
                .and_modify(|t| *t = (*t).min(swap.block_time))
                .or_insert(swap.block_time);

            if swap.block_time <= cutoff {
                if swap.block_time >= baseline_floor && swap.is_priced {
                    if let Some(p_in) = Self::swap_token_price_usd(swap, &swap.mint_in) {
                        pre_cutoff_obs.insert(
                            (swap.mint_in.as_str(), swap.pool_pubkey.as_str()),
                            (swap.block_time, p_in),
                        );
                    }
                    if let Some(p_out) = Self::swap_token_price_usd(swap, &swap.mint_out) {
                        pre_cutoff_obs.insert(
                            (swap.mint_out.as_str(), swap.pool_pubkey.as_str()),
                            (swap.block_time, p_out),
                        );
                    }
                }
                continue;
            }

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
                acc.all_swaps.push(swap);
                if swap.is_priced
                    && let Some(usd) = swap.usd_amount
                {
                    acc.sell_usd += usd;
                    acc.priced_usd_sum += usd;
                    acc.priced_token_qty +=
                        Self::swap_ui_qty(&swap.raw_amount_in, swap.decimals_in);
                    *acc.pool_vols
                        .entry(swap.pool_pubkey.as_str())
                        .or_insert(0.0) += usd;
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
                acc.all_swaps.push(swap);
                if swap.is_priced
                    && let Some(usd) = swap.usd_amount
                {
                    acc.buy_usd += usd;
                    acc.priced_usd_sum += usd;
                    acc.priced_token_qty +=
                        Self::swap_ui_qty(&swap.raw_amount_out, swap.decimals_out);
                    *acc.pool_vols
                        .entry(swap.pool_pubkey.as_str())
                        .or_insert(0.0) += usd;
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

            // Deterministic reference pool tie-break: (liquidity_usd, window_volume_usd, lexical pubkey).
            let reference_pool = acc
                .pool_vols
                .iter()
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
                        .all_swaps
                        .iter()
                        .rev()
                        .filter(|s| s.pool_pubkey == *ref_pool)
                        .find_map(|s| {
                            if as_of - s.block_time <= self.baseline_freshness_secs {
                                Self::swap_token_price_usd(s, mint).map(|p| (s.block_time, p))
                            } else {
                                None
                            }
                        });

                    let pre_obs = pre_cutoff_obs
                        .get(&(mint, ref_pool.as_str()))
                        .copied()
                        .filter(|(ts, _)| cutoff - *ts <= self.baseline_freshness_secs);

                    let first_seen = first_seen_mint.get(mint).copied().unwrap_or(as_of);
                    let launch_older_than_window = first_seen <= cutoff || pre_obs.is_some();

                    let (cur_p, base_p, ret) = match (end_obs, pre_obs) {
                        (Some((_, cp)), Some((_, bp))) if bp > 0.0 && launch_older_than_window => {
                            (Some(cp), Some(bp), Some(100.0 * (cp / bp - 1.0)))
                        }
                        (Some((_, cp)), _) => (Some(cp), pre_obs.map(|(_, bp)| bp), None),
                        _ => (None, pre_obs.map(|(_, bp)| bp), None),
                    };

                    // Build 20-bucket sparkline from reference pool executions in (cutoff, as_of].
                    let mut buckets: Vec<Option<f64>> = vec![None; 20];
                    let span = (as_of - cutoff).max(1) as f64;
                    for s in &acc.all_swaps {
                        if s.pool_pubkey == *ref_pool
                            && let Some(p) = Self::swap_token_price_usd(s, mint)
                        {
                            let idx = (((s.block_time - cutoff) as f64 / span) * 20.0)
                                .floor()
                                .clamp(0.0, 19.0) as usize;
                            buckets[idx] = Some(p);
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

            for swap in self.swaps_in_window(cutoff, as_of) {
                if !swap.is_priced || !market.includes(&swap.venue) {
                    continue;
                }
                for m in [swap.mint_in.as_str(), swap.mint_out.as_str()] {
                    if let Some(ref_opt) = card_ref_by_mint.get(m)
                        && (*ref_opt).is_none_or(|rp| rp == swap.pool_pubkey)
                        && let Some(p) = Self::swap_token_price_usd(swap, m)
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
            .swaps
            .iter()
            .rev()
            .filter(|swap| market.includes(&swap.venue))
            .take(40)
            .map(|s| self.to_tape_item(s))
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
                Market::All | Market::Raydium => "",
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
