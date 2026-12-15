use crate::db::SwapRow;
use crate::pricing::is_quote_mint;
use std::collections::{HashMap, HashSet};

pub(crate) const WHALE_MIN_USD: f64 = 5_000.0;

pub(crate) type SwapKey<'a> = (&'a str, &'a str, i64);
type SweepGroup<'a> = (HashSet<&'a str>, Vec<SwapKey<'a>>);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SwapFlowFlags {
    pub is_arb: bool,
    pub is_whale: bool,
    pub is_sweep: bool,
    pub is_sandwich: bool,
}

fn swap_key(swap: &SwapRow) -> SwapKey<'_> {
    (
        swap.signature.as_str(),
        swap.instruction_path.as_str(),
        swap.event_ordinal,
    )
}

fn ui_qty(raw: &str, decimals: u8) -> f64 {
    let parsed = raw.parse::<u128>().unwrap_or(0);
    (parsed as f64) / 10_f64.powi(i32::from(decimals))
}

fn whale_threshold_usd(swaps: &[&SwapRow]) -> f64 {
    let mut priced: Vec<f64> = swaps
        .iter()
        .filter_map(|s| {
            (s.is_priced)
                .then_some(s.usd_amount)
                .flatten()
                .filter(|u| u.is_finite() && *u > 0.0)
        })
        .collect();
    if priced.len() < 20 {
        return WHALE_MIN_USD;
    }
    priced.sort_by(|a, b| a.total_cmp(b));
    let idx = ((priced.len() as f64) * 0.95).floor() as usize;
    let p95 = priced[idx.min(priced.len() - 1)];
    p95.max(WHALE_MIN_USD)
}

pub(crate) fn classify_swaps<'a>(swaps: &[&'a SwapRow]) -> HashMap<SwapKey<'a>, SwapFlowFlags> {
    let mut flags: HashMap<SwapKey<'a>, SwapFlowFlags> = HashMap::with_capacity(swaps.len());
    if swaps.is_empty() {
        return flags;
    }

    let whale_cutoff = whale_threshold_usd(swaps);
    let mut by_sig: HashMap<&'a str, Vec<&'a SwapRow>> = HashMap::new();
    let mut by_slot_pool: HashMap<(i64, &'a str), Vec<&'a SwapRow>> = HashMap::new();

    for &swap in swaps {
        let entry = flags.entry(swap_key(swap)).or_default();
        if swap.is_priced
            && let Some(usd) = swap.usd_amount
            && usd >= whale_cutoff
        {
            entry.is_whale = true;
        }
        by_sig
            .entry(swap.signature.as_str())
            .or_default()
            .push(swap);
        by_slot_pool
            .entry((swap.slot, swap.pool_pubkey.as_str()))
            .or_default()
            .push(swap);
    }

    // 1. Atomic arb & multi-pool sweep classification within each transaction signature.
    for sig_swaps in by_sig.values() {
        if sig_swaps.len() < 2 {
            continue;
        }

        // Accumulate (bought_qty, sold_qty) per non-quote mint (fallback to all mints if quote-only).
        let has_non_quote = sig_swaps
            .iter()
            .any(|s| !is_quote_mint(&s.mint_in) || !is_quote_mint(&s.mint_out));
        let mut mint_io: HashMap<&'a str, (f64, f64)> = HashMap::new();
        for &s in sig_swaps {
            if !has_non_quote || !is_quote_mint(&s.mint_in) {
                mint_io.entry(s.mint_in.as_str()).or_default().1 +=
                    ui_qty(&s.raw_amount_in, s.decimals_in);
            }
            if !has_non_quote || !is_quote_mint(&s.mint_out) {
                mint_io.entry(s.mint_out.as_str()).or_default().0 +=
                    ui_qty(&s.raw_amount_out, s.decimals_out);
            }
        }

        let arb_mints: HashSet<&'a str> = mint_io
            .into_iter()
            .filter_map(|(mint, (bought, sold))| {
                if bought > 0.0 && sold > 0.0 {
                    let denom = bought.max(sold);
                    if (bought - sold).abs() / denom <= 0.15 {
                        return Some(mint);
                    }
                }
                None
            })
            .collect();

        if !arb_mints.is_empty() {
            for &s in sig_swaps {
                if arb_mints.contains(s.mint_in.as_str()) || arb_mints.contains(s.mint_out.as_str())
                {
                    flags.entry(swap_key(s)).or_default().is_arb = true;
                }
            }
        }

        // Multi-pool sweeps across non-arb swaps in the same signature.
        let mut sweep_groups: HashMap<(&'a str, bool), SweepGroup<'a>> = HashMap::new();
        for &s in sig_swaps {
            let key = swap_key(s);
            if flags.get(&key).is_some_and(|f| f.is_arb) {
                continue;
            }
            if !is_quote_mint(&s.mint_out) {
                let entry = sweep_groups.entry((s.mint_out.as_str(), true)).or_default();
                entry.0.insert(s.pool_pubkey.as_str());
                entry.1.push(key);
            }
            if !is_quote_mint(&s.mint_in) {
                let entry = sweep_groups.entry((s.mint_in.as_str(), false)).or_default();
                entry.0.insert(s.pool_pubkey.as_str());
                entry.1.push(key);
            }
        }
        for (_, (pools, keys)) in sweep_groups {
            if pools.len() >= 2 {
                for key in keys {
                    flags.entry(key).or_default().is_sweep = true;
                }
            }
        }
    }

    // 2. Same-slot sandwich / MEV bracket detection on each (slot, pool).
    for mut group in by_slot_pool.into_values() {
        if group.len() < 3 {
            continue;
        }
        group.sort_by_key(|s| (s.tx_index.unwrap_or(0), s.event_ordinal));
        for i in 0..group.len() {
            let front = group[i];
            let Some(attacker) = front.trader_wallet.as_deref().filter(|w| !w.is_empty()) else {
                continue;
            };
            let max_k = (i + 6).min(group.len() - 1);
            for k in (i + 2)..=max_k {
                let back = group[k];
                if back.trader_wallet.as_deref() != Some(attacker) {
                    continue;
                }
                if back.mint_in != front.mint_out || back.mint_out != front.mint_in {
                    continue;
                }
                let mut victims = Vec::new();
                for &mid in &group[(i + 1)..k] {
                    if mid.trader_wallet.as_deref() != Some(attacker)
                        && mid.mint_in == front.mint_in
                        && mid.mint_out == front.mint_out
                    {
                        victims.push(mid);
                    }
                }
                if !victims.is_empty() {
                    flags.entry(swap_key(front)).or_default().is_sandwich = true;
                    flags.entry(swap_key(back)).or_default().is_sandwich = true;
                    for victim in victims {
                        flags.entry(swap_key(victim)).or_default().is_sandwich = true;
                    }
                    break;
                }
            }
        }
    }

    flags
}

/// Quarantine pools whose latest price deviates >= 3x from the cross-venue volume-weighted median.
pub(crate) fn quarantined_pools<'a>(pool_prices: &[(&'a str, f64, f64)]) -> HashSet<&'a str> {
    let mut valid: Vec<(&'a str, f64, f64)> = pool_prices
        .iter()
        .copied()
        .filter(|(_, price, _)| price.is_finite() && *price > 0.0)
        .collect();
    if valid.len() < 2 {
        return HashSet::new();
    }

    valid.sort_by(|a, b| a.1.total_cmp(&b.1));
    let total_weight: f64 = valid.iter().map(|(_, _, vol)| vol.max(1.0)).sum();
    let half = total_weight * 0.5;
    let mut cum = 0.0;
    let mut median = valid[valid.len() / 2].1;
    for (_, price, vol) in &valid {
        cum += vol.max(1.0);
        if cum >= half {
            median = *price;
            break;
        }
    }
    if !median.is_finite() || median <= 0.0 {
        return HashSet::new();
    }

    let outliers: HashSet<&'a str> = valid
        .iter()
        .filter(|(_, price, _)| *price > median * 3.0 || *price < median / 3.0)
        .map(|(pool, _, _)| *pool)
        .collect();

    if outliers.len() == valid.len() {
        HashSet::new()
    } else {
        outliers
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pricing::WSOL_MINT as SOL_MINT;

    const TOKEN_X: &str = "TokenX1111111111111111111111111111111111111";

    #[allow(clippy::too_many_arguments)]
    fn make_swap(
        sig: &str,
        path: &str,
        ord: i64,
        slot: i64,
        tx_index: i64,
        pool: &str,
        trader: Option<&str>,
        mint_in: &str,
        mint_out: &str,
        raw_in: &str,
        raw_out: &str,
        usd: f64,
    ) -> SwapRow {
        SwapRow {
            cluster: "mainnet-beta".to_string(),
            signature: sig.to_string(),
            instruction_path: path.to_string(),
            event_ordinal: ord,
            slot,
            tx_index: Some(tx_index),
            block_time: 1_700_000_000,
            pool_pubkey: pool.to_string(),
            venue: "dlmm".to_string(),
            trader_wallet: trader.map(str::to_string),
            variant: "swap".to_string(),
            swap_for_y: true,
            mint_in: mint_in.to_string(),
            mint_out: mint_out.to_string(),
            raw_amount_in: raw_in.to_string(),
            raw_amount_out: raw_out.to_string(),
            decimals_in: 6,
            decimals_out: 6,
            quote_mint: Some(SOL_MINT.to_string()),
            usd_amount: Some(usd),
            quote_price_usd: Some(150.0),
            quote_source: Some("cg".to_string()),
            quote_age_secs: Some(0),
            is_priced: true,
            fee_raw: "0".to_string(),
            protocol_fee_raw: "0".to_string(),
            fee_bps: "0".to_string(),
            created_at: 1_700_000_000,
        }
    }

    #[test]
    fn detects_atomic_arb_and_multi_pool_sweeps_and_whales() {
        let arb_leg1 = make_swap(
            "arb-sig",
            "0",
            0,
            10,
            1,
            "pool-a",
            Some("bot"),
            SOL_MINT,
            TOKEN_X,
            "1000000",
            "5000000",
            6000.0,
        );
        let arb_leg2 = make_swap(
            "arb-sig",
            "1",
            0,
            10,
            1,
            "pool-b",
            Some("bot"),
            TOKEN_X,
            SOL_MINT,
            "5000000",
            "1050000",
            6100.0,
        );
        let sweep1 = make_swap(
            "sweep-sig",
            "0",
            0,
            11,
            1,
            "pool-a",
            Some("buyer"),
            SOL_MINT,
            TOKEN_X,
            "200000",
            "1000000",
            1200.0,
        );
        let sweep2 = make_swap(
            "sweep-sig",
            "1",
            0,
            11,
            1,
            "pool-b",
            Some("buyer"),
            SOL_MINT,
            TOKEN_X,
            "300000",
            "1400000",
            1800.0,
        );
        let swaps = vec![&arb_leg1, &arb_leg2, &sweep1, &sweep2];
        let classified = classify_swaps(&swaps);

        let f_arb1 = classified[&("arb-sig", "0", 0)];
        assert!(f_arb1.is_arb);
        assert!(f_arb1.is_whale);
        assert!(!f_arb1.is_sweep);

        let f_sw1 = classified[&("sweep-sig", "0", 0)];
        assert!(!f_sw1.is_arb);
        assert!(f_sw1.is_sweep);
        assert!(!f_sw1.is_whale);
    }

    #[test]
    fn detects_same_slot_sandwich_bracket() {
        let front = make_swap(
            "f",
            "0",
            0,
            50,
            1,
            "pool-x",
            Some("mev-bot"),
            SOL_MINT,
            TOKEN_X,
            "100",
            "1000",
            1000.0,
        );
        let victim = make_swap(
            "v",
            "0",
            0,
            50,
            2,
            "pool-x",
            Some("retail"),
            SOL_MINT,
            TOKEN_X,
            "50",
            "450",
            500.0,
        );
        let back = make_swap(
            "b",
            "0",
            0,
            50,
            3,
            "pool-x",
            Some("mev-bot"),
            TOKEN_X,
            SOL_MINT,
            "1000",
            "110",
            1100.0,
        );
        let classified = classify_swaps(&[&back, &victim, &front]);
        assert!(classified[&("f", "0", 0)].is_sandwich);
        assert!(classified[&("v", "0", 0)].is_sandwich);
        assert!(classified[&("b", "0", 0)].is_sandwich);
    }

    #[test]
    fn quarantines_outlier_pool_from_volume_weighted_median() {
        let q = quarantined_pools(&[
            ("healthy-1", 10.0, 50_000.0),
            ("healthy-2", 10.4, 40_000.0),
            ("zombie-outlier", 95.0, 100.0),
        ]);
        assert!(q.contains("zombie-outlier"));
        assert!(!q.contains("healthy-1"));
        assert!(!q.contains("healthy-2"));
    }
}
