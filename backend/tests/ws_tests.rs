use axum::{
    body::Body,
    http::{Request, StatusCode},
};
use futures_util::{SinkExt, StreamExt};
use http_body_util::BodyExt;
use orderblock_backend::analytics::{CompletenessStatus, RankingMode, TimeWindow};
use orderblock_backend::config::AppConfig;
use orderblock_backend::db::{
    IngestCheckpoint, MintRow, PoolRow, SwapRow, commit_tx_swaps, enqueue_pending_signatures,
    init_db, save_checkpoint, update_mint_metadata, upsert_mint_decimals, upsert_pool,
};
use orderblock_backend::decoder::dlmm::DecodedLbPair;
use orderblock_backend::routes::build_router;
use orderblock_backend::state::AppState;
use serde_json::{Value, json};
use tokio::net::TcpListener;
use tokio_tungstenite::connect_async;
use tokio_tungstenite::tungstenite::Message as WsMsg;
use tower::ServiceExt;

const USDC_MINT: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
const TEST_MINT: &str = "JUPyiwrYJFskUPiHa7hkeR8VUtAeFoSYbKedZNsDvCN";
const TEST_POOL: &str = "PoolJUPUSDC11111111111111111111111111111111";

fn decoded_test_pool() -> DecodedLbPair {
    DecodedLbPair {
        token_x_mint: TEST_MINT.to_string(),
        token_y_mint: USDC_MINT.to_string(),
        reserve_x: "resX".to_string(),
        reserve_y: "resY".to_string(),
        bin_step: 20,
        active_id: 1,
        pair_type: 0,
        token_x_program_flag: 0,
        token_y_program_flag: 0,
    }
}

fn make_swap(sig: &str, ts: i64, usd: f64, swap_for_y: bool) -> SwapRow {
    let (mint_in, mint_out, raw_in, raw_out, dec_in, dec_out) = if swap_for_y {
        // user sends TEST_MINT in, receives USDC -> sell TEST_MINT
        (
            TEST_MINT.to_string(),
            USDC_MINT.to_string(),
            "100000000", // 100 tokens @ 6 dec
            "100000000", // 100 USDC @ 6 dec
            6u8,
            6u8,
        )
    } else {
        // user sends USDC in, receives TEST_MINT -> buy TEST_MINT
        (
            USDC_MINT.to_string(),
            TEST_MINT.to_string(),
            "200000000", // 200 USDC
            "150000000", // 150 tokens
            6u8,
            6u8,
        )
    };
    SwapRow {
        cluster: "mainnet-beta".to_string(),
        signature: sig.to_string(),
        instruction_path: "0.0".to_string(),
        event_ordinal: 0,
        slot: 480_337_500,
        tx_index: Some(1),
        block_time: ts,
        pool_pubkey: TEST_POOL.to_string(),
        venue: "dlmm".to_string(),
        trader_wallet: Some("Trader1111111111111111111111111111111111111".to_string()),
        variant: "swap2".to_string(),
        swap_for_y,
        mint_in,
        mint_out,
        raw_amount_in: raw_in.to_string(),
        raw_amount_out: raw_out.to_string(),
        decimals_in: dec_in,
        decimals_out: dec_out,
        quote_mint: Some(USDC_MINT.to_string()),
        usd_amount: Some(usd),
        quote_price_usd: Some(1.0),
        quote_source: Some("fixed_test".to_string()),
        quote_age_secs: Some(0),
        is_priced: true,
        fee_raw: "100".to_string(),
        protocol_fee_raw: "10".to_string(),
        fee_bps: "10".to_string(),
        created_at: ts,
    }
}

async fn seed_db_metadata(db: &sqlx::SqlitePool, now: i64) {
    upsert_pool(
        db,
        TEST_POOL,
        "dlmm",
        &decoded_test_pool(),
        Some(50_000.0),
        "test",
        now,
    )
    .await
    .unwrap();

    upsert_mint_decimals(db, TEST_MINT, 6, "spl-token")
        .await
        .unwrap();

    update_mint_metadata(
        db,
        TEST_MINT,
        6,
        Some("JUP"),
        Some("Jupiter"),
        Some("DeFi"),
        None,
        Some("jupiter-exchange-solana"),
        Some(1.25),
        Some(50_000.0),
        None,
        now,
    )
    .await
    .unwrap();
}

async fn rest_snapshot(app: &axum::Router, query: &str) -> Value {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri(format!("/api/v1/snapshot?{query}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&body).unwrap()
}

#[tokio::test]
async fn websocket_subscribe_delta_inspect_and_window_switch() {
    let mut cfg = AppConfig::from_env();
    cfg.frontend_upstream = None;
    cfg.enable_ingest = false;
    cfg.min_liquidity_usd = 100.0;
    cfg.min_swaps_window = 1;

    let db = init_db("sqlite::memory:").await.unwrap();
    let now = chrono::Utc::now().timestamp();
    seed_db_metadata(&db, now).await;

    let initial_swap = make_swap(
        "SigInitial1111111111111111111111111111111111",
        now - 120,
        100.0,
        true,
    );
    commit_tx_swaps(
        &db,
        &[initial_swap],
        &[],
        "SigInitial1111111111111111111111111111111111",
        now,
    )
    .await
    .unwrap();

    let state = AppState::initialize(cfg, db.clone()).await.unwrap();
    let app = build_router(state.clone(), "http://localhost:0");
    let query = "window=1h&ranking=gainers";
    let rest = rest_snapshot(&app, query).await;
    let rest_app = app.clone();

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let url = format!("ws://{addr}/ws");
    let (mut ws, _) = connect_async(&url).await.expect("connect ws");

    // 1. Subscribe on 1h gainers
    ws.send(WsMsg::Text(
        json!({
            "type": "subscribe",
            "requestId": "req-1",
            "window": "1h",
            "ranking": "gainers",
            "search": "jUpItEr"
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let first_msg: Value = loop {
        if let Some(Ok(WsMsg::Text(txt))) = ws.next().await {
            let parsed: Value = serde_json::from_str(&txt).unwrap();
            if parsed["type"] == "snapshot" {
                break parsed;
            }
        }
    };
    assert_eq!(first_msg["requestId"], "req-1");
    assert_eq!(first_msg["subscriptionId"], "sub-1");
    assert_eq!(first_msg["window"], "1h");
    assert_eq!(rest["subscriptionId"], "rest");
    assert_eq!(first_msg["rows"], rest["rows"]);
    assert_eq!(first_msg["searchUniverse"].as_array().unwrap().len(), 1);
    assert_eq!(first_msg["searchUniverse"][0]["mint"], TEST_MINT);
    assert!(rest["searchUniverse"].as_array().unwrap().len() > 1);
    assert!(
        first_msg["rows"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["symbol"] == "JUP")
    );

    // 2. Push a new live swap & verify batched delta + trades arrive on sub-1
    let live_swap = make_swap(
        "SigLive2222222222222222222222222222222222222",
        now - 5,
        200.0,
        false,
    );
    commit_tx_swaps(
        &db,
        std::slice::from_ref(&live_swap),
        &[],
        &live_swap.signature,
        now,
    )
    .await
    .unwrap();
    {
        let mut guard = state.analytics.write().await;
        guard.ingest_swap(live_swap);
    }
    let _ = state.notify_tx.send(());

    let mut got_delta = false;
    let mut got_trades = false;
    for _ in 0..10 {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(2), ws.next())
            .await
            .expect("delta timeout")
            .unwrap()
            .unwrap();
        if let WsMsg::Text(txt) = frame {
            let v: Value = serde_json::from_str(&txt).unwrap();
            if v["type"] == "delta" && v["subscriptionId"] == "sub-1" {
                for field in [
                    "coverageStart",
                    "completeness",
                    "telemetry",
                    "pricedFraction",
                    "venueVolumeUsd",
                    "venueBuyShare",
                    "totalExecutions",
                    "uniqueSignatures",
                    "breadth",
                    "groups",
                    "pulsePoints",
                    "cards",
                    "searchUniverse",
                ] {
                    assert!(v.get(field).is_some(), "legacy delta omitted {field}");
                }
                let jup = v["upserts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|u| u["mint"] == TEST_MINT)
                    .expect("JUP upsert");
                assert_eq!(jup["swaps"], 2);
                got_delta = true;
            } else if v["type"] == "trades" && v["subscriptionId"] == "sub-1" {
                assert_eq!(v["trades"].as_array().unwrap().len(), 1);
                got_trades = true;
            }
            if got_delta && got_trades {
                break;
            }
        }
    }
    assert!(got_delta && got_trades);
    let updated = rest_snapshot(&rest_app, query).await;
    assert_eq!(updated["totalExecutions"], 2);
    assert!(updated["seq"].as_u64().unwrap() > rest["seq"].as_u64().unwrap());

    // Checkpoint telemetry can change even when no new swap advances the sequence.
    state.analytics.write().await.telemetry.pending_count = 3;
    let checkpoint = rest_snapshot(&rest_app, query).await;
    assert_eq!(checkpoint["seq"], updated["seq"]);
    assert_eq!(checkpoint["telemetry"]["pendingCount"], 3);

    // 3. Inspect mint
    ws.send(WsMsg::Text(
        json!({
            "type": "inspect",
            "requestId": "req-inspect",
            "mint": TEST_MINT
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let detail_msg: Value = loop {
        if let Some(Ok(WsMsg::Text(txt))) = ws.next().await {
            let v: Value = serde_json::from_str(&txt).unwrap();
            if v["type"] == "detail" && v["requestId"] == "req-inspect" {
                break v;
            }
        }
    };
    assert_eq!(detail_msg["detail"]["mint"], TEST_MINT);
    assert_eq!(detail_msg["detail"]["swapsCount"], 2);
    assert_eq!(
        detail_msg["detail"]["poolContributions"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // 4. Switch window to 5m -> new subscriptionId sub-2
    ws.send(WsMsg::Text(
        json!({
            "type": "subscribe",
            "requestId": "req-2",
            "window": "5m",
            "ranking": "most_traded"
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let second_snap: Value = loop {
        if let Some(Ok(WsMsg::Text(txt))) = ws.next().await {
            let v: Value = serde_json::from_str(&txt).unwrap();
            if v["type"] == "snapshot" && v["requestId"] == "req-2" {
                break v;
            }
        }
    };
    assert_eq!(second_snap["subscriptionId"], "sub-2");
    assert_eq!(second_snap["window"], "5m");
    assert_eq!(second_snap["ranking"], "most_traded");

    // A single notification can contain more swaps than the 40-row preview.
    {
        let mut engine = state.analytics.write().await;
        for index in 0..55 {
            engine.ingest_swap(make_swap(&format!("burst-{index}"), now, 1.0, false));
        }
        let mut other = make_swap("other", now, 1.0, true);
        other.venue = "raydium_cpmm".into();
        engine.ingest_swap(other);
    }
    let _ = state.notify_tx.send(());
    loop {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(3), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let WsMsg::Text(txt) = frame {
            let message: Value = serde_json::from_str(&txt).unwrap();
            if message["type"] == "trades" {
                let trades = message["trades"].as_array().unwrap();
                assert_eq!(trades.len(), 55);
                assert!(
                    trades
                        .iter()
                        .all(|t| t["signature"].as_str().unwrap().starts_with("burst-"))
                );
                break;
            }
        }
    }
}

#[tokio::test]
async fn websocket_compact_deltas_omit_unchanged_fields_when_opted_in() {
    let mut cfg = AppConfig::from_env();
    cfg.frontend_upstream = None;
    cfg.enable_ingest = false;
    cfg.min_liquidity_usd = 100.0;
    cfg.min_swaps_window = 1;

    let db = init_db("sqlite::memory:").await.unwrap();
    let now = chrono::Utc::now().timestamp();
    seed_db_metadata(&db, now).await;
    let mut initial_swap = make_swap(
        "CompactInitial111111111111111111111111111111",
        now - 20,
        100.0,
        true,
    );
    initial_swap.venue = "raydium_cpmm".into();
    commit_tx_swaps(
        &db,
        &[initial_swap.clone()],
        &[],
        &initial_swap.signature,
        now,
    )
    .await
    .unwrap();

    let state = AppState::initialize(cfg, db.clone()).await.unwrap();
    let app = build_router(state.clone(), "http://localhost:0");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });
    let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
    ws.send(WsMsg::Text(
        json!({
            "type": "subscribe", "requestId": "compact-1", "market": "raydium_cpmm",
            "window": "1h", "ranking": "gainers", "search": "no-match", "compactDeltas": true
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let first: Value = loop {
        if let Some(Ok(WsMsg::Text(text))) = ws.next().await {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value["type"] == "snapshot" {
                break value;
            }
        }
    };
    assert_eq!(first["searchUniverse"].as_array().unwrap().len(), 0);

    let mut next_swap = make_swap(
        "CompactNext2222222222222222222222222222222",
        now - 5,
        120.0,
        false,
    );
    next_swap.venue = "raydium_cpmm".into();
    commit_tx_swaps(
        &db,
        std::slice::from_ref(&next_swap),
        &[],
        &next_swap.signature,
        now,
    )
    .await
    .unwrap();
    state.analytics.write().await.ingest_swap(next_swap);
    let _ = state.notify_tx.send(());

    let delta: Value = loop {
        let frame = tokio::time::timeout(std::time::Duration::from_secs(3), ws.next())
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        if let WsMsg::Text(text) = frame {
            let value: Value = serde_json::from_str(&text).unwrap();
            if value["type"] == "delta" {
                break value;
            }
        }
    };
    assert!(delta["seq"].as_u64().unwrap() > first["seq"].as_u64().unwrap());
    let updated = rest_snapshot(
        &build_router(state, "http://localhost:0"),
        "market=raydium_cpmm&window=1h&ranking=gainers&search=no-match",
    )
    .await;
    for field in [
        "coverageStart",
        "completeness",
        "telemetry",
        "pricedFraction",
        "venueVolumeUsd",
        "venueBuyShare",
        "totalExecutions",
        "uniqueSignatures",
        "breadth",
        "groups",
        "pulsePoints",
        "cards",
        "searchUniverse",
    ] {
        if first[field] == updated[field] {
            assert!(
                delta.get(field).is_none(),
                "unchanged compact field {field} was serialized"
            );
        } else {
            assert!(
                delta.get(field).is_some(),
                "changed compact field {field} was omitted"
            );
        }
    }
    let omitted_results = ["cards", "searchUniverse"]
        .into_iter()
        .filter(|field| delta.get(*field).is_none())
        .count();
    assert!(
        omitted_results > 0,
        "unchanged empty result arrays should be omitted"
    );
}

#[tokio::test]
async fn mid_backfill_restart_recovery_preserves_partial_status_and_totals() {
    let dir = std::env::temp_dir().join(format!("ob_recovery_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let db_path = dir.join("recover.db");
    let db_url = format!("sqlite://{}", db_path.display());

    let mut cfg = AppConfig::from_env();
    cfg.frontend_upstream = None;
    cfg.enable_ingest = false;
    cfg.min_liquidity_usd = 100.0;
    cfg.min_swaps_window = 1;

    let now = chrono::Utc::now().timestamp();
    let swaps = vec![
        make_swap(
            "RecSig111111111111111111111111111111111111111",
            now - 300,
            100.0,
            true,
        ),
        make_swap(
            "RecSig222222222222222222222222222222222222222",
            now - 60,
            200.0,
            false,
        ),
    ];

    {
        let db = init_db(&db_url).await.unwrap();
        seed_db_metadata(&db, now).await;

        commit_tx_swaps(
            &db,
            &swaps,
            &[],
            "RecSig222222222222222222222222222222222222222",
            now,
        )
        .await
        .unwrap();
        // Simulate mid-backfill state: backfill_complete=false & unresolved pending signature on disk
        save_checkpoint(
            &db,
            &IngestCheckpoint {
                id: cfg.solana_cluster.clone(),
                last_covered_slot: 480_337_500,
                last_covered_block_time: now - 60,
                last_covered_signature: Some(
                    "RecSig222222222222222222222222222222222222222".to_string(),
                ),
                coverage_start_time: now - 300,
                backfill_cursor_signature: Some(
                    "RecSig111111111111111111111111111111111111111".to_string(),
                ),
                backfill_complete: false,
                updated_at: now,
            },
        )
        .await
        .unwrap();
        enqueue_pending_signatures(
            &db,
            &[(
                "PendingGapSig3333333333333333333333333333333333",
                Some(480_337_501),
                Some(now - 30),
                "backfill",
            )],
            now,
        )
        .await
        .unwrap();
        db.close().await;
    }

    // Reopen DB on fresh process restart
    let reopened_db = init_db(&db_url).await.unwrap();
    let recovered_state = AppState::initialize(cfg.clone(), reopened_db)
        .await
        .unwrap();
    let snap_recovered = {
        let guard = recovered_state.analytics.read().await;
        assert_eq!(guard.telemetry.coverage_status, CompletenessStatus::Partial);
        assert_eq!(guard.telemetry.pending_count, 1);
        guard.build_snapshot(TimeWindow::H1, RankingMode::Gainers, "restart", None)
    };

    // Compare against clean in-memory replay over same swaps
    let clean_db = init_db("sqlite::memory:").await.unwrap();
    commit_tx_swaps(
        &clean_db,
        &swaps,
        &[],
        "RecSig222222222222222222222222222222222222222",
        now,
    )
    .await
    .unwrap();
    let clean_state = AppState::initialize(cfg, clean_db).await.unwrap();
    {
        let mut guard = clean_state.analytics.write().await;
        guard.pools.insert(
            TEST_POOL.to_string(),
            PoolRow {
                pool_pubkey: TEST_POOL.to_string(),
                venue: "dlmm".to_string(),
                token_x_mint: TEST_MINT.to_string(),
                token_y_mint: USDC_MINT.to_string(),
                reserve_x: "resX".to_string(),
                reserve_y: "resY".to_string(),
                bin_step: 20,
                active_id: 1,
                pair_type: 0,
                token_x_program_flag: 0,
                token_y_program_flag: 0,
                liquidity_usd: Some(50_000.0),
                source: "test".to_string(),
                updated_at: now,
            },
        );
        guard.mints.insert(
            TEST_MINT.to_string(),
            MintRow {
                mint_pubkey: TEST_MINT.to_string(),
                decimals: 6,
                token_program: "spl-token".to_string(),
                symbol: Some("JUP".to_string()),
                name: Some("Jupiter".to_string()),
                category: Some("DeFi".to_string()),
                image_url: None,
                coingecko_id: None,
                spot_price_usd: Some(1.25),
                liquidity_usd: Some(50_000.0),
                market_cap_usd: None,
                metadata_updated_at: Some(now),
            },
        );
    }
    let snap_clean = clean_state.analytics.read().await.build_snapshot(
        TimeWindow::H1,
        RankingMode::Gainers,
        "clean",
        None,
    );

    assert_eq!(snap_recovered.completeness, CompletenessStatus::Partial);
    assert_eq!(snap_recovered.venue_volume_usd, snap_clean.venue_volume_usd);
    assert_eq!(snap_recovered.total_executions, snap_clean.total_executions);
    assert_eq!(snap_recovered.rows.len(), snap_clean.rows.len());
    assert_eq!(
        snap_recovered.rows[0].volume_usd,
        snap_clean.rows[0].volume_usd
    );
    assert_eq!(
        snap_recovered.rows[0].net_flow_usd,
        snap_clean.rows[0].net_flow_usd
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn market_snapshots_and_details_share_only_selected_executions() {
    use orderblock_backend::venues::Market;

    let mut config = AppConfig::from_env();
    config.frontend_upstream = None;
    config.enable_ingest = false;
    let db = init_db("sqlite::memory:").await.unwrap();
    let state = AppState::initialize(config, db).await.unwrap();
    let now = chrono::Utc::now().timestamp();
    let meteora = make_swap("cross-dex", now, 100.0, false);
    let mut orca = make_swap("cross-dex", now, 200.0, true);
    orca.venue = "orca_whirlpool".into();
    orca.instruction_path = "0.1".into();
    orca.pool_pubkey = "whirlpool".into();
    let mut wavebreak = make_swap("curve", now, 300.0, false);
    wavebreak.venue = "orca_wavebreak".into();
    wavebreak.pool_pubkey = "curve-pool".into();
    let mut cpmm = make_swap("cross-dex", now, 400.0, false);
    cpmm.venue = "raydium_cpmm".into();
    cpmm.instruction_path = "0.2".into();
    cpmm.pool_pubkey = "cpmm-pool".into();
    let mut launchlab = make_swap("launch", now, 500.0, false);
    launchlab.venue = "raydium_launchlab".into();
    launchlab.pool_pubkey = "launch-pool".into();
    {
        let mut analytics = state.analytics.write().await;
        analytics.ingest_swap(meteora);
        analytics.ingest_swap(orca);
        analytics.ingest_swap(wavebreak);
        analytics.ingest_swap(cpmm);
        analytics.ingest_swap(launchlab);
    }
    let app = build_router(state.clone(), "http://localhost:0");
    let (all, orca, meteora, whirlpool, raydium, cpmm) = tokio::join!(
        rest_snapshot(&app, "market=all"),
        rest_snapshot(&app, "market=orca"),
        rest_snapshot(&app, "market=meteora"),
        rest_snapshot(&app, "market=orca_whirlpool"),
        rest_snapshot(&app, "market=raydium"),
        rest_snapshot(&app, "market=raydium_cpmm"),
    );
    for (snapshot, market, executions, transactions, volume) in [
        (all, "all", 5, 3, 1500.0),
        (orca, "orca", 2, 2, 500.0),
        (meteora, "meteora", 1, 1, 100.0),
        (whirlpool, "orca_whirlpool", 1, 1, 200.0),
        (raydium, "raydium", 2, 2, 900.0),
        (cpmm, "raydium_cpmm", 1, 1, 400.0),
    ] {
        assert_eq!(snapshot["market"], market);
        assert_eq!(snapshot["totalExecutions"], executions);
        assert_eq!(snapshot["uniqueSignatures"], transactions);
        assert_eq!(snapshot["venueVolumeUsd"], volume);
        assert_eq!(snapshot["tape"].as_array().unwrap().len(), executions);
    }

    let detail = state
        .analytics
        .token_detail(Market::Orca, TEST_MINT.into(), TimeWindow::H1)
        .await;
    assert_eq!(detail.swaps_count, 2);
    assert_eq!(detail.volume_usd, 500.0);
    assert!(
        detail
            .recent_swaps
            .iter()
            .all(|swap| swap.venue.starts_with("orca_"))
    );

    let detail = state
        .analytics
        .token_detail(Market::Raydium, TEST_MINT.into(), TimeWindow::H1)
        .await;
    assert_eq!(detail.swaps_count, 2);
    assert_eq!(detail.volume_usd, 900.0);
    assert!(
        detail
            .recent_swaps
            .iter()
            .all(|swap| swap.venue.starts_with("raydium_"))
    );
}

#[tokio::test]
async fn websocket_streams_multiple_trade_bursts_with_contiguous_delta_seq() {
    let mut cfg = AppConfig::from_env();
    cfg.frontend_upstream = None;
    cfg.enable_ingest = false;
    cfg.min_liquidity_usd = 100.0;
    cfg.min_swaps_window = 1;

    let db = init_db("sqlite::memory:").await.unwrap();
    let now = chrono::Utc::now().timestamp();
    seed_db_metadata(&db, now).await;

    let state = AppState::initialize(cfg, db).await.unwrap();
    let app = build_router(state.clone(), "http://localhost:0");
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, app).await;
    });

    let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.unwrap();
    ws.send(WsMsg::Text(
        json!({
            "type": "subscribe",
            "requestId": "req-burst",
            "window": "5m",
            "ranking": "most_traded"
        })
        .to_string()
        .into(),
    ))
    .await
    .unwrap();

    let snap: Value = loop {
        if let Some(Ok(WsMsg::Text(txt))) = ws.next().await {
            let v: Value = serde_json::from_str(&txt).unwrap();
            if v["type"] == "snapshot" {
                break v;
            }
        }
    };
    let mut expected_delta_seq = snap["seq"].as_u64().unwrap();

    for wave in 0..2 {
        {
            let mut guard = state.analytics.write().await;
            for i in 0..10 {
                guard.ingest_swap(make_swap(
                    &format!("wave-{wave}-{i}"),
                    now + wave,
                    50.0,
                    false,
                ));
            }
        }
        let _ = state.notify_tx.send(());
        tokio::time::sleep(std::time::Duration::from_millis(80)).await;
    }

    let mut received_trades = 0usize;
    let mut received_deltas = 0usize;
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(3);
    while tokio::time::Instant::now() < deadline && (received_trades < 20 || received_deltas == 0) {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if let Ok(Some(Ok(WsMsg::Text(txt)))) = tokio::time::timeout(remaining, ws.next()).await {
            let v: Value = serde_json::from_str(&txt).unwrap();
            match v["type"].as_str() {
                Some("trades") => {
                    received_trades += v["trades"].as_array().unwrap().len();
                }
                Some("delta") => {
                    assert_eq!(v["prevSeq"].as_u64().unwrap(), expected_delta_seq);
                    expected_delta_seq = v["seq"].as_u64().unwrap();
                    received_deltas += 1;
                }
                Some("resync_required") => panic!("unexpected resync_required: {v}"),
                _ => {}
            }
        }
    }

    assert_eq!(received_trades, 20);
    assert!(received_deltas >= 1);
}
