# Graph Report - graphify-backend  (2026-12-12)

## Corpus Check
- cluster-only mode — file stats not available

## Summary
- 662 nodes · 1511 edges · 38 communities (29 shown, 9 thin omitted)
- Extraction: 95% EXTRACTED · 5% INFERRED · 0% AMBIGUOUS · INFERRED: 82 edges (avg confidence: 0.84)
- Token cost: 0 input · 0 output

## Graph Freshness
- Built from commit: `2cf6b6e7`
- Run `git rev-parse HEAD` and compare to check if the graph is stale.
- Run `graphify update .` after code changes (no API cost).

## Community Hubs (Navigation)
- ingest/mod.rs
- pricing/mod.rs
- AppState
- decoder_tests.rs
- venues.rs
- analytics/snapshot.rs
- raydium.rs
- decoder/mod.rs
- ws_tests.rs
- TimeWindow
- orca.rs
- AnalyticsEngine
- dlmm.rs
- proxy.rs
- 0001_init.sql
- api_tests.rs
- dbc.rs
- raydium_tests.rs
- market.rs
- health.rs
- RpcTransaction
- dlmm_pro.rs
- ws.rs
- damm_v2.rs
- swap_context.rs
- Market
- routes/mod.rs
- hashmap
- Fill
- ServerWsMessage
- MeteoraVenue
- 0003_market_coverage.sql
- init_db
- orderblock-backend
- lib.rs
- orderblock-backend

## God Nodes (most connected - your core abstractions)
1. `Market` - 29 edges
2. `AnalyticsEngine` - 26 edges
3. `TimeWindow` - 25 edges
4. `RpcTransaction` - 22 edges
5. `AppState` - 22 edges
6. `SnapshotPayload` - 21 edges
7. `MarketState` - 20 edges
8. `run_block_enrich_and_price_stage()` - 20 edges
9. `SwapRow` - 19 edges
10. `DecodedLbPair` - 19 edges

## Surprising Connections (you probably didn't know these)
- `replaying_same_transaction_twice_is_idempotent_in_sqlite()` --calls--> `commit_tx_swaps()`  [INFERRED]
  tests/decoder_tests.rs → src/db.rs
- `mid_backfill_restart_recovery_preserves_partial_status_and_totals()` --calls--> `commit_tx_swaps()`  [INFERRED]
  tests/ws_tests.rs → src/db.rs
- `websocket_subscribe_delta_inspect_and_window_switch()` --calls--> `commit_tx_swaps()`  [INFERRED]
  tests/ws_tests.rs → src/db.rs
- `replaying_same_transaction_twice_is_idempotent_in_sqlite()` --calls--> `load_swaps_since()`  [INFERRED]
  tests/decoder_tests.rs → src/db.rs
- `mid_backfill_restart_recovery_preserves_partial_status_and_totals()` --calls--> `save_checkpoint()`  [INFERRED]
  tests/ws_tests.rs → src/db.rs

## Import Cycles
- 2-file cycle: `src/analytics/mod.rs -> src/analytics/snapshot.rs -> src/analytics/mod.rs`

## Communities (38 total, 9 thin omitted)

### Community 0 - "ingest/mod.rs"
Cohesion: 0.06
Nodes (52): AppConfig, commit_block_swaps(), commit_tx_swaps(), count_pending_signatures(), count_unknown_variants(), IngestCheckpoint, insert_swap_row(), insert_unknown_variant_row() (+44 more)

### Community 1 - "pricing/mod.rs"
Cohesion: 0.07
Nodes (23): CoinGeckoPlan, Demo, Pro, insert_quote_points(), load_quote_history_since(), MintRow, PoolRow, update_mint_metadata() (+15 more)

### Community 2 - "AppState"
Cohesion: 0.07
Nodes (26): decode_pool(), decode_pool(), Invocation<'a>, SwapInstruction, SwapTransaction<'a>, Catalog, CatalogPool, PricingEngine (+18 more)

### Community 3 - "decoder_tests.rs"
Cohesion: 0.08
Nodes (13): decode_transaction(), decodes_damm_v1_swap_via_inner_spl_transfers(), decodes_dbc_swap2_and_swap3_events(), decodes_dlmm_pro_swap_and_evt_swap(), decodes_real_mainnet_damm_v2_swap2(), decodes_real_mainnet_dlmm_swap2_without_double_counting(), decodes_routed_multi_hop_and_excludes_failed_and_deposits(), encode_swap_event() (+5 more)

### Community 4 - "venues.rs"
Cohesion: 0.13
Nodes (13): AppError, BadRequest, NotFound, ServiceUnavailable, ErrorBody, get_order_detail(), list_orders(), ListOrdersQuery (+5 more)

### Community 5 - "analytics/snapshot.rs"
Cohesion: 0.11
Nodes (21): BUY_EXACT_IN, BUY_EXACT_OUT, clmm_route(), decode_raydium_swaps(), POOL_STATE, SELL_EXACT_IN, SELL_EXACT_OUT, Swap (+13 more)

### Community 6 - "raydium.rs"
Cohesion: 0.16
Nodes (5): AnalyticsEngine, AnalyticsEngine, short_mint(), AnalyticsEngine, RankedSnapshot

### Community 7 - "decoder/mod.rs"
Cohesion: 0.11
Nodes (15): RankingMode, Gainers, Losers, MostTraded, TopSellers, TimeWindow, H1, H6 (+7 more)

### Community 8 - "ws_tests.rs"
Cohesion: 0.13
Nodes (15): decode_orca_swaps(), FeeAmounts, FeeKey, SWAP, SWAP_V2, SwapVariant, Legacy, Single (+7 more)

### Community 9 - "TimeWindow"
Cohesion: 0.24
Nodes (17): BreadthInfo, CompletenessStatus, Current, Partial, Synchronizing, GroupMetric, IngestTelemetry, OhlcvCandle (+9 more)

### Community 10 - "orca.rs"
Cohesion: 0.12
Nodes (15): DLMM_SDK_REPO, IX_SWAP, IX_SWAP2, IX_SWAP_EXACT_OUT, IX_SWAP_EXACT_OUT2, IX_SWAP_WITH_PRICE_IMPACT, IX_SWAP_WITH_PRICE_IMPACT2, KNOWN_NON_SWAP_DISCS (+7 more)

### Community 11 - "AnalyticsEngine"
Cohesion: 0.14
Nodes (7): decoded_test_pool(), rest_snapshot(), seed_db_metadata(), TEST_MINT, TEST_POOL, USDC_MINT, websocket_subscribe_delta_inspect_and_window_switch()

### Community 12 - "dlmm.rs"
Cohesion: 0.15
Nodes (3): forward_ws(), proxy_fallback(), ProxyConfig

### Community 13 - "proxy.rs"
Cohesion: 0.16
Nodes (16): idx_pending_retry, idx_pools_mints, idx_quote_history_mint_ts, idx_swaps_mint_in_time, idx_swaps_mint_out_time, idx_swaps_pool_time, idx_swaps_time, ingest_checkpoints (+8 more)

### Community 14 - "0001_init.sql"
Cohesion: 0.14
Nodes (15): parse_spl_token_transfer(), parse_evt_swap2(), parse_dbc_cpi_event(), parse_swap_v1_event(), parse_swap_v2_event(), ParsedSwapEvt, DLMM_PRO_IDL_REVISION, DLMM_PRO_POOL_DISCRIMINATOR (+7 more)

### Community 15 - "api_tests.rs"
Cohesion: 0.14
Nodes (13): DAMM_V1_IDL_REVISION, DAMM_V1_POOL_DISCRIMINATOR, DAMM_V1_SDK_REPO, DammV1SwapMeta, extract_swap_accounts(), IX_DAMM_V1_SWAP, KNOWN_NON_SWAP_DISCS, extract_swap_accounts() (+5 more)

### Community 17 - "dbc.rs"
Cohesion: 0.13
Nodes (12): DBC_IDL_REVISION, DBC_SDK_REPO, DBC_VIRTUAL_POOL_DISCRIMINATOR, EVT_DBC_SWAP, EVT_DBC_SWAP2, EVT_DBC_SWAP2_HOOK, EVT_DBC_SWAP3, EVT_DBC_SWAP3_HOOK (+4 more)

### Community 18 - "raydium_tests.rs"
Cohesion: 0.19
Nodes (3): MarketData, SnapshotCell, SnapshotKey

### Community 19 - "market.rs"
Cohesion: 0.22
Nodes (10): RAYDIUM_CLMM, RAYDIUM_STABLE, decode(), internal_clmm_router_records_each_hop_with_a_distinct_ordinal(), replays_mainnet_raydium_swaps_at_their_execution_paths(), stable_amm_matches_vaults_in_current_and_legacy_swaps(), transfer(), USDC (+2 more)

### Community 21 - "RpcTransaction"
Cohesion: 0.36
Nodes (11): DecodedSwapEvent, RpcTransaction, TxDecodeOutput, decode_meteora_transaction(), decode_trade_transaction(), flush_frame(), decode(), decodes_direct_whirlpool_variants_and_excludes_positions_and_failures() (+3 more)

### Community 22 - "dlmm_pro.rs"
Cohesion: 0.23
Nodes (8): RpcLoadedAddresses, RpcTxMeta, SPL_TOKEN_PROGRAM_ID, amount_at(), Movement, SwapInstruction<'a>, SwapTransaction, token_movement()

### Community 24 - "damm_v2.rs"
Cohesion: 0.18
Nodes (6): Market, All, Meteora, Orca, Raydium, Venue

### Community 26 - "Market"
Cohesion: 0.27
Nodes (7): DAMM_V1_PROGRAM_ID, DAMM_V2_IDL_REVISION, DAMM_V2_PROGRAM_ID, DBC_PROGRAM_ID, DLMM_PRO_PROGRAM_ID, health_check(), HealthResponse

### Community 27 - "routes/mod.rs"
Cohesion: 0.20
Nodes (7): DAMM_V2_POOL_DISCRIMINATOR, DAMM_V2_SDK_REPO, EVT_SWAP2_DISCRIMINATOR, IX_DAMM_V2_SWAP, IX_DAMM_V2_SWAP2, KNOWN_NON_SWAP_DISCS, ANCHOR_EVENT_CPI_TAG

### Community 28 - "hashmap"
Cohesion: 0.31
Nodes (3): Coverage, Range, waits_for_missing_parent_and_tolerates_skipped_slots_and_replays()

### Community 29 - "Fill"
Cohesion: 0.25
Nodes (7): MeteoraVenue, DammV1, DammV2, Dbc, Dlmm, DlmmPro, SwapFrame

### Community 30 - "ServerWsMessage"
Cohesion: 0.25
Nodes (3): DLMM_IDL_VERSION, DLMM_PROGRAM_ID, DLMM_SDK_COMMIT

### Community 31 - "MeteoraVenue"
Cohesion: 0.25
Nodes (8): ServerWsMessage, Delta, Detail, Error, Heartbeat, ResyncRequired, Snapshot, Trades

### Community 32 - "0003_market_coverage.sql"
Cohesion: 0.33
Nodes (7): enqueue_pending_signatures(), init_db(), health_and_rest_snapshot_return_expected_metadata(), replaying_same_transaction_twice_is_idempotent_in_sqlite(), make_swap(), market_snapshots_and_details_share_only_selected_executions(), mid_backfill_restart_recovery_preserves_partial_status_and_totals()

## Knowledge Gaps
- **50 isolated node(s):** `Demo`, `Pro`, `PricingEngine`, `Meteora`, `Orca` (+45 more)
  These have ≤1 connection - possible missing edges. (Counts symbols only; 235 node(s) total have ≤1 connection when file, concept and rationale nodes are included.)
- **9 thin communities (<3 nodes) omitted from report** — run `graphify query` to explore isolated nodes.

## Suggested Questions
_Questions this graph is uniquely positioned to answer:_

- **Why does `AppState` connect `venues.rs` to `ingest/mod.rs`, `pricing/mod.rs`, `AppState`, `AnalyticsEngine`, `health.rs`, `swap_context.rs`, `Market`, `ServerWsMessage`?**
  _High betweenness centrality (0.082) - this node is a cross-community bridge._
- **What connects `Demo`, `Pro`, `PricingEngine` to the rest of the system?**
  _50 weakly-connected nodes found - possible missing edges._
- **Should `ingest/mod.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06324786324786325 - nodes in this community are weakly interconnected._
- **Why does `RpcTransaction` connect `RpcTransaction` to `ingest/mod.rs`, `AppState`, `decoder_tests.rs`, `analytics/snapshot.rs`, `ws_tests.rs`, `orca.rs`, `damm_v1.rs`, `market.rs`, `dlmm_pro.rs`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Should `pricing/mod.rs` be split into smaller, more focused modules?**
  _Cohesion score 0.06560283687943262 - nodes in this community are weakly interconnected._
- **Why does `DecodedLbPair` connect `ingest/mod.rs` to `AppState`, `analytics/snapshot.rs`, `orca.rs`, `AnalyticsEngine`, `0001_init.sql`, `api_tests.rs`, `dbc.rs`, `routes/mod.rs`?**
  _High betweenness centrality (0.066) - this node is a cross-community bridge._
- **Should `AppState` be split into smaller, more focused modules?**
  _Cohesion score 0.06859903381642513 - nodes in this community are weakly interconnected._