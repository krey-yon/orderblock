use super::snapshot::SnapshotInput;
use super::{
    AnalyticsEngine, OhlcvCandle, PoolContribution, RankedSnapshot, RankingMode, TimeWindow,
    TokenDetailPayload, short_mint,
};
use crate::db::SwapRow;
use crate::venues::Market;
use std::collections::{HashMap, HashSet, VecDeque};

impl AnalyticsEngine {
    pub fn build_token_detail(&self, mint: &str, window: TimeWindow) -> TokenDetailPayload {
        let market = Market::default();
        let input = SnapshotInput::from_engine(self, market, window);
        let ranked = input.rank_snapshot(market, window, RankingMode::MostTraded);
        input.token_detail(market, mint, window, &ranked)
    }
}

impl SnapshotInput {
    pub(crate) fn token_detail(
        &self,
        market: Market,
        mint: &str,
        window: TimeWindow,
        ranked: &RankedSnapshot,
    ) -> TokenDetailPayload {
        let as_of = self.as_of;
        let candle_secs = window.candle_secs();

        let mut buy_usd = 0.0_f64;
        let mut sell_usd = 0.0_f64;
        let mut priced_token_qty = 0.0_f64;
        let mut priced_usd_sum = 0.0_f64;
        let mut swaps_count = 0_usize;
        let mut unique_sigs = HashSet::new();
        let mut traders = HashSet::new();

        let mut pool_acc: HashMap<String, (usize, f64, f64, f64)> = HashMap::new();
        let mut candle_acc: HashMap<i64, OhlcvCandle> = HashMap::new();
        let mut recent = VecDeque::with_capacity(50);
        let window_swaps: Vec<&SwapRow> = self
            .window_swaps()
            .iter()
            .map(|swap| swap.as_ref())
            .collect();
        let flow_flags = super::microstructure::classify_swaps(&window_swaps);

        for &swap in &window_swaps {
            let is_buy = swap.mint_out == mint;
            let is_sell = swap.mint_in == mint;
            if (!is_buy && !is_sell) || !market.includes(&swap.venue) {
                continue;
            }

            swaps_count += 1;
            unique_sigs.insert(swap.signature.as_str());
            if let Some(w) = swap.trader_wallet.as_deref()
                && !w.is_empty()
            {
                traders.insert(w);
            }

            let token_qty = if is_buy {
                AnalyticsEngine::swap_ui_qty(&swap.raw_amount_out, swap.decimals_out)
            } else {
                AnalyticsEngine::swap_ui_qty(&swap.raw_amount_in, swap.decimals_in)
            };

            let usd = if swap.is_priced {
                swap.usd_amount.unwrap_or(0.0)
            } else {
                0.0
            };

            if swap.is_priced && usd > 0.0 {
                priced_usd_sum += usd;
                priced_token_qty += token_qty;
                if is_buy {
                    buy_usd += usd;
                } else {
                    sell_usd += usd;
                }
            }

            let pe = pool_acc
                .entry(swap.pool_pubkey.clone())
                .or_insert((0, 0.0, 0.0, 0.0));
            pe.0 += 1;
            if swap.is_priced {
                pe.1 += usd;
                if is_buy {
                    pe.2 += usd;
                } else {
                    pe.3 += usd;
                }
            }

            if let Some(p) = AnalyticsEngine::swap_token_price_usd(swap, mint) {
                let c_ts = swap.block_time.div_euclid(candle_secs) * candle_secs;
                candle_acc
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

            if recent.len() == 50 {
                recent.pop_front();
            }
            recent.push_back(swap);
        }

        let mut ohlcv: Vec<OhlcvCandle> = candle_acc.into_values().collect();
        ohlcv.sort_by_key(|c| c.time);

        let mut pool_contributions: Vec<PoolContribution> = pool_acc
            .into_iter()
            .map(|(pool_pubkey, (swaps, volume_usd, b_usd, s_usd))| {
                let pinfo = self.pools.get(&pool_pubkey);
                let txm = pinfo.map(|p| p.token_x_mint.clone()).unwrap_or_default();
                let tym = pinfo.map(|p| p.token_y_mint.clone()).unwrap_or_default();
                let pair_label = if !txm.is_empty() && !tym.is_empty() {
                    format!(
                        "{}/{}",
                        self.display_symbol(&txm),
                        self.display_symbol(&tym)
                    )
                } else {
                    short_mint(&pool_pubkey)
                };
                PoolContribution {
                    pool_pubkey: pool_pubkey.clone(),
                    venue: pinfo
                        .map(|p| p.venue.clone())
                        .unwrap_or_else(|| "dlmm".to_string()),
                    token_x_mint: txm,
                    token_y_mint: tym,
                    pair_label,
                    bin_step: pinfo.map(|p| p.bin_step),
                    liquidity_usd: pinfo.and_then(|p| p.liquidity_usd),
                    swaps,
                    volume_usd,
                    buy_usd: b_usd,
                    sell_usd: s_usd,
                }
            })
            .collect();
        pool_contributions.sort_by(|a, b| b.volume_usd.total_cmp(&a.volume_usd));

        let vwap_usd = if priced_token_qty > 0.0 {
            Some(priced_usd_sum / priced_token_qty)
        } else {
            None
        };

        let row_match = ranked.detail_row(mint);

        TokenDetailPayload {
            mint: mint.to_string(),
            symbol: self.display_symbol(mint),
            name: self.display_name(mint),
            category: row_match
                .map(|r| r.category.clone())
                .unwrap_or_else(|| "Unclassified".to_string()),
            window,
            as_of,
            price_usd: row_match.and_then(|r| r.price_usd),
            return_pct: row_match.and_then(|r| r.return_pct),
            vwap_usd,
            directional_cvd_usd: row_match.map_or(0.0, |r| r.directional_cvd_usd),
            ofi_score: row_match.map_or(0.0, |r| r.ofi_score),
            arb_volume_usd: row_match.map_or(0.0, |r| r.arb_volume_usd),
            whale_net_flow_usd: row_match.map_or(0.0, |r| r.whale_net_flow_usd),
            sweep_count: row_match.map_or(0, |r| r.sweep_count),
            sandwich_count: row_match.map_or(0, |r| r.sandwich_count),
            buy_usd,
            sell_usd,
            volume_usd: buy_usd + sell_usd,
            net_flow_usd: buy_usd - sell_usd,
            swaps_count,
            unique_signatures_count: unique_sigs.len(),
            distinct_traders_count: traders.len(),
            liquidity_usd: row_match.and_then(|r| r.liquidity_usd),
            reference_pool: row_match.and_then(|r| r.reference_pool.clone()),
            ohlcv,
            pool_contributions,
            recent_swaps: recent
                .into_iter()
                .rev()
                .map(|swap| {
                    let flags = flow_flags
                        .get(&(
                            swap.signature.as_str(),
                            swap.instruction_path.as_str(),
                            swap.event_ordinal,
                        ))
                        .copied()
                        .unwrap_or_default();
                    self.to_tape_item_with_flags(swap, flags)
                })
                .collect(),
        }
    }
}
