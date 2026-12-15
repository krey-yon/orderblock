use orderblock_backend::analytics::{AnalyticsEngine, RankingMode, TimeWindow};
use orderblock_backend::db::{MintRow, PoolRow, SwapRow};
use orderblock_backend::pricing::{USDC_MINT, WSOL_MINT};

fn make_pool(pubkey: &str, tx: &str, ty: &str, liq: Option<f64>) -> PoolRow {
    PoolRow {
        pool_pubkey: pubkey.to_string(),
        venue: "dlmm".to_string(),
        token_x_mint: tx.to_string(),
        token_y_mint: ty.to_string(),
        reserve_x: "rx".to_string(),
        reserve_y: "ry".to_string(),
        bin_step: 20,
        active_id: 0,
        pair_type: 0,
        token_x_program_flag: 0,
        token_y_program_flag: 0,
        liquidity_usd: liq,
        source: "test".to_string(),
        updated_at: 1_000_000,
    }
}

fn make_mint(mint: &str, sym: &str, liq: Option<f64>) -> MintRow {
    MintRow {
        mint_pubkey: mint.to_string(),
        decimals: 6,
        token_program: "spl-token".to_string(),
        symbol: Some(sym.to_string()),
        name: Some(sym.to_string()),
        category: None,
        image_url: None,
        coingecko_id: None,
        spot_price_usd: None,
        liquidity_usd: liq,
        market_cap_usd: None,
        metadata_updated_at: Some(1_000_000),
    }
}

#[allow(clippy::too_many_arguments)]
fn make_swap(
    sig: &str,
    path: &str,
    block_time: i64,
    pool: &str,
    mint_in: &str,
    mint_out: &str,
    raw_in: u64,
    raw_out: u64,
    usd: Option<f64>,
    quote_mint: Option<&str>,
) -> SwapRow {
    SwapRow {
        cluster: "mainnet-beta".to_string(),
        signature: sig.to_string(),
        instruction_path: path.to_string(),
        event_ordinal: 0,
        slot: 100,
        tx_index: Some(0),
        block_time,
        pool_pubkey: pool.to_string(),
        venue: "dlmm".to_string(),
        trader_wallet: Some("Trader111".to_string()),
        variant: "swap2".to_string(),
        swap_for_y: false,
        mint_in: mint_in.to_string(),
        mint_out: mint_out.to_string(),
        raw_amount_in: raw_in.to_string(),
        raw_amount_out: raw_out.to_string(),
        decimals_in: 6,
        decimals_out: 6,
        quote_mint: quote_mint.map(str::to_string),
        usd_amount: usd,
        quote_price_usd: usd.map(|_| 1.0),
        quote_source: usd.map(|_| "coingecko_pro_chart".to_string()),
        quote_age_secs: usd.map(|_| 10),
        is_priced: usd.is_some(),
        fee_raw: "100".to_string(),
        protocol_fee_raw: "10".to_string(),
        fee_bps: "100".to_string(),
        created_at: block_time,
    }
}

#[test]
fn rolling_boundaries_breadth_routed_volume_and_stale_baselines() {
    let mut engine = AnalyticsEngine::new(5_000.0, 2, 900, 1_800);
    let t_now = 1_800_000_000_i64;
    engine.now_override = Some(t_now);

    let tok_up = "TokUp111111111111111111111111111111111111111";
    let tok_dn = "TokDn111111111111111111111111111111111111111";
    let tok_new = "TokNew11111111111111111111111111111111111111";
    let tok_low_liq = "TokLow11111111111111111111111111111111111111";

    engine.pools.insert(
        "PoolUp".into(),
        make_pool("PoolUp", tok_up, USDC_MINT, Some(50_000.0)),
    );
    engine.pools.insert(
        "PoolDn".into(),
        make_pool("PoolDn", tok_dn, USDC_MINT, Some(50_000.0)),
    );
    engine.pools.insert(
        "PoolNew".into(),
        make_pool("PoolNew", tok_new, USDC_MINT, Some(50_000.0)),
    );
    engine.pools.insert(
        "PoolLow".into(),
        make_pool("PoolLow", tok_low_liq, USDC_MINT, Some(100.0)),
    );
    engine.pools.insert(
        "PoolQuote".into(),
        make_pool("PoolQuote", WSOL_MINT, USDC_MINT, Some(500_000.0)),
    );

    engine
        .mints
        .insert(tok_up.into(), make_mint(tok_up, "TUP", Some(50_000.0)));
    engine
        .mints
        .insert(tok_dn.into(), make_mint(tok_dn, "TDN", Some(50_000.0)));
    engine
        .mints
        .insert(tok_new.into(), make_mint(tok_new, "TNEW", Some(50_000.0)));
    engine.mints.insert(
        tok_low_liq.into(),
        make_mint(tok_low_liq, "TLOW", Some(100.0)),
    );

    // 1h cutoff is t_now - 3600. Swap at exact cutoff must be excluded from (T - 3600, T],
    // while acting as valid pre-cutoff baseline!
    engine.ingest_swap(make_swap(
        "s0",
        "0",
        t_now - 3600,
        "PoolUp",
        USDC_MINT,
        tok_up,
        100_000_000,
        100_000_000,
        Some(100.0),
        Some(USDC_MINT),
    )); // $1.00 at exact cutoff
    engine.ingest_swap(make_swap(
        "s1",
        "0",
        t_now - 100,
        "PoolUp",
        USDC_MINT,
        tok_up,
        150_000_000,
        100_000_000,
        Some(150.0),
        Some(USDC_MINT),
    )); // $1.50 (+50%)
    engine.ingest_swap(make_swap(
        "s2",
        "0",
        t_now - 50,
        "PoolUp",
        tok_up,
        USDC_MINT,
        50_000_000,
        75_000_000,
        Some(75.0),
        Some(USDC_MINT),
    )); // $1.50 sell

    // tok_dn: baseline $2.00 before cutoff, now $1.60 (-20%).
    engine.ingest_swap(make_swap(
        "s3",
        "0",
        t_now - 3700,
        "PoolDn",
        USDC_MINT,
        tok_dn,
        200_000_000,
        100_000_000,
        Some(200.0),
        Some(USDC_MINT),
    ));
    engine.ingest_swap(make_swap(
        "s4",
        "0",
        t_now - 90,
        "PoolDn",
        tok_dn,
        USDC_MINT,
        100_000_000,
        160_000_000,
        Some(160.0),
        Some(USDC_MINT),
    ));
    engine.ingest_swap(make_swap(
        "s5",
        "0",
        t_now - 40,
        "PoolDn",
        tok_dn,
        USDC_MINT,
        50_000_000,
        80_000_000,
        Some(80.0),
        Some(USDC_MINT),
    ));

    // tok_new: launched inside 1h window -> return_pct must be None (unavailable).
    engine.ingest_swap(make_swap(
        "s6",
        "0",
        t_now - 500,
        "PoolNew",
        USDC_MINT,
        tok_new,
        50_000_000,
        50_000_000,
        Some(50.0),
        Some(USDC_MINT),
    ));
    engine.ingest_swap(make_swap(
        "s7",
        "0",
        t_now - 100,
        "PoolNew",
        USDC_MINT,
        tok_new,
        60_000_000,
        50_000_000,
        Some(60.0),
        Some(USDC_MINT),
    ));

    // tok_low_liq: below $5k liquidity threshold -> excluded from breadth, unpriced swap still counted.
    engine.ingest_swap(make_swap(
        "s8",
        "0",
        t_now - 80,
        "PoolLow",
        USDC_MINT,
        tok_low_liq,
        10_000_000,
        10_000_000,
        None,
        None,
    ));
    engine.ingest_swap(make_swap(
        "s9",
        "0",
        t_now - 70,
        "PoolLow",
        USDC_MINT,
        tok_low_liq,
        10_000_000,
        10_000_000,
        Some(10.0),
        Some(USDC_MINT),
    ));

    // Routed multi-leg transaction (2 legs in one signature) + quote/quote swap (USDC -> SOL).
    engine.ingest_swap(make_swap(
        "s_routed",
        "0.0",
        t_now - 20,
        "PoolQuote",
        USDC_MINT,
        WSOL_MINT,
        100_000_000,
        2_000_000_000,
        Some(100.0),
        Some(USDC_MINT),
    ));
    engine.ingest_swap(make_swap(
        "s_routed",
        "0.2",
        t_now - 20,
        "PoolUp",
        WSOL_MINT,
        tok_up,
        2_000_000_000,
        66_666_666,
        Some(100.0),
        Some(WSOL_MINT),
    ));

    let snap_1h = engine.build_snapshot(TimeWindow::H1, RankingMode::Gainers, "sub-1", None);

    // Venue volume sums each priced execution in (cutoff, as_of] ONCE:
    // 150 + 75 + 160 + 80 + 50 + 60 + 10 + 100 + 100 = 785.0 (s0 at exact cutoff excluded; s8 unpriced excluded).
    assert!((snap_1h.venue_volume_usd - 785.0).abs() < 1e-6);
    // Total executions = 10 (s1..s9 + 2 legs of s_routed); unique signatures = 9!
    assert_eq!(snap_1h.total_executions, 10);
    assert_eq!(snap_1h.unique_signatures, 9);

    // Venue buy share excludes quote/quote leg (100 USD):
    // Non-quote priced universe = 785 - 100 = 685. Buys = 150 + 50 + 60 + 10 + 100 = 370.
    assert!((snap_1h.venue_buy_share.unwrap() - (370.0 / 685.0)).abs() < 1e-6);

    // Breadth: eligible non-quote tokens = tok_up, tok_dn, tok_new (3); excluded = tok_low_liq (1).
    assert_eq!(snap_1h.breadth.eligible, 3);
    assert_eq!(snap_1h.breadth.excluded, 1);
    assert_eq!(snap_1h.breadth.advancing, 1);
    assert_eq!(snap_1h.breadth.declining, 1);

    let up_row = snap_1h.rows.iter().find(|r| r.mint == tok_up).unwrap();
    assert!((up_row.return_pct.unwrap() - 50.0).abs() < 1e-4);

    let dn_row = snap_1h.rows.iter().find(|r| r.mint == tok_dn).unwrap();
    assert!((dn_row.return_pct.unwrap() + 20.0).abs() < 1e-4);

    let new_row = snap_1h.rows.iter().find(|r| r.mint == tok_new).unwrap();
    assert!(new_row.return_pct.is_none());

    let low_row = snap_1h.rows.iter().find(|r| r.mint == tok_low_liq).unwrap();
    assert!(!low_row.eligible);
    assert_eq!(low_row.unpriced_swaps, 1);
    assert_eq!(low_row.swaps, 2);

    // 5m window (cutoff = t_now - 300) excludes tok_new's s6 (-500s) and includes s1..s9 (-100s..-20s).
    let snap_5m = engine.build_snapshot(TimeWindow::M5, RankingMode::MostTraded, "sub-2", None);
    assert_eq!(snap_5m.total_executions, 9);
}

#[test]
fn all_four_windows_stale_baseline_inactive_and_replay_benchmark() {
    let mut engine = AnalyticsEngine::new(5_000.0, 1, 900, 1_800);
    let t_now = 1_800_000_000_i64;
    engine.now_override = Some(t_now);

    let tok_inactive = "TokInact111111111111111111111111111111111111";
    let tok_stale = "TokStale111111111111111111111111111111111111";
    engine.pools.insert(
        "PoolInact".into(),
        make_pool("PoolInact", tok_inactive, USDC_MINT, Some(20_000.0)),
    );
    engine.pools.insert(
        "PoolStale".into(),
        make_pool("PoolStale", tok_stale, USDC_MINT, Some(20_000.0)),
    );
    engine.mints.insert(
        tok_inactive.into(),
        make_mint(tok_inactive, "TINA", Some(20_000.0)),
    );
    engine.mints.insert(
        tok_stale.into(),
        make_mint(tok_stale, "TSTL", Some(20_000.0)),
    );

    // tok_inactive: traded 20m ago (in 1h & 6h, absent in 5m & 15m)
    engine.ingest_swap(make_swap(
        "in1",
        "0",
        t_now - 1200,
        "PoolInact",
        USDC_MINT,
        tok_inactive,
        100_000_000,
        100_000_000,
        Some(100.0),
        Some(USDC_MINT),
    ));
    // tok_stale: baseline 4h before 15m cutoff (way beyond 1800s freshness limit), latest 100s ago -> return_pct None
    engine.ingest_swap(make_swap(
        "st1",
        "0",
        t_now - 15_000,
        "PoolStale",
        USDC_MINT,
        tok_stale,
        100_000_000,
        100_000_000,
        Some(100.0),
        Some(USDC_MINT),
    ));
    engine.ingest_swap(make_swap(
        "st2",
        "0",
        t_now - 100,
        "PoolStale",
        USDC_MINT,
        tok_stale,
        120_000_000,
        100_000_000,
        Some(120.0),
        Some(USDC_MINT),
    ));

    let s5 = engine.build_snapshot(TimeWindow::M5, RankingMode::Gainers, "w5", None);
    let s15 = engine.build_snapshot(TimeWindow::M15, RankingMode::Gainers, "w15", None);
    let s1h = engine.build_snapshot(TimeWindow::H1, RankingMode::Gainers, "w1h", None);
    let s6h = engine.build_snapshot(TimeWindow::H6, RankingMode::Gainers, "w6h", None);

    assert!(!s5.rows.iter().any(|r| r.mint == tok_inactive));
    assert!(!s15.rows.iter().any(|r| r.mint == tok_inactive));
    assert!(s1h.rows.iter().any(|r| r.mint == tok_inactive));
    assert!(s6h.rows.iter().any(|r| r.mint == tok_inactive));

    let stale_15 = s15.rows.iter().find(|r| r.mint == tok_stale).unwrap();
    assert!(stale_15.return_pct.is_none());

    // Benchmark 2,000 swap ingest + snapshot generation
    let started = std::time::Instant::now();
    for i in 0..2000_i64 {
        let sig = format!("BenchSig{i:036}");
        engine.ingest_swap(make_swap(
            &sig,
            "0.0",
            t_now - (i % 3500),
            "PoolStale",
            USDC_MINT,
            tok_stale,
            100_000_000,
            100_000_000,
            Some(100.0),
            Some(USDC_MINT),
        ));
    }
    let ingest_elapsed = started.elapsed();
    let snap_start = std::time::Instant::now();
    let bench_snap = engine.build_snapshot(TimeWindow::H1, RankingMode::MostTraded, "bench", None);
    let snap_elapsed = snap_start.elapsed();
    let swaps_per_sec = 2000.0 / ingest_elapsed.as_secs_f64();
    println!(
        "BENCHMARK_ANALYTICS: ingested 2000 swaps in {:.2}ms ({:.0} swaps/s); 1h snapshot in {:.2}ms ({} execs)",
        ingest_elapsed.as_secs_f64() * 1000.0,
        swaps_per_sec,
        snap_elapsed.as_secs_f64() * 1000.0,
        bench_snap.total_executions
    );
    assert!(bench_snap.total_executions >= 2000);
}
