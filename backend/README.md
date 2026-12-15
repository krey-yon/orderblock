# orderblock-backend

Rust Axum, Tokio, and SQLite (WAL) backend for **Solana mainnet markets**. It indexes 30 DEX program addresses across 17 venue brands: Meteora (DLMM, DAMM v2, DAMM v1, DLMM Pro, DBC), Orca (Whirlpool, immutable Whirlpool, Token Swap V1/V2, Wavebreak), Raydium (AMM v4, CPMM, CLMM, LaunchLab, Stable), PumpSwap, Manifest, Byreal, HumidiFi, ZeroFi, PancakeSwap, MetaDAO, Hadron, Jup Lend, Omnipair, Saros AMM/DLMM, FluxBeam, Dexlab, and DefiTuna.

## Market Data Path

`src/ingest/` fetches finalized blocks through a round-robin RPC pool with per-endpoint cooldowns, per-endpoint and aggregate rate limits, an optional daily request budget, and a persistent gap/retry ledger for missed or failed slots. Live finalized work is prioritized; historical backfill walks newest-to-oldest toward the configured contiguous coverage window. Decoded program events are priced from quote-asset history and committed atomically to SQLite.

`src/analytics/` owns rolling windows, rankings, breadth, microstructure flags, sparklines, and token detail. `src/market.rs` shares one ranked snapshot per market, window, and ranking across REST and WebSocket clients until the next market write. Search filters the shared ranked rows. Token detail reuses the most-traded ranking for its window. `src/pricing/` refreshes SOL/USDC/USDT quote history, enriches mint metadata, and syncs the CoinGecko DEX catalog used for pool liquidity and categories.

From the repository root, `pnpm start:terminal` builds and runs the optimized Rust binary alongside the production Next.js frontend. Build the frontend first with `pnpm build`.

`src/venues.rs` supplies the program registry, market identifiers, and UI catalog. A registry change triggers historical replay under a fresh coverage checkpoint. The API reports `synchronizing`, `partial`, or `current` coverage; `GET /ready` returns HTTP 503 with reasons until the coverage window is contiguous, unresolved gaps are zero, the latest block is fresh, and the WebSocket is connected. During initial backfill, `503` with `coverage_incomplete` is expected until live and historical coverage catches up. `src/analytics/microstructure.rs` classifies whale, arb, sweep, and sandwich heuristics; see [docs/signals.md](../docs/signals.md) and [docs/solana-dex-coverage.md](../docs/solana-dex-coverage.md).

## Verified Meteora DLMM Decoder Revision

- **Program ID**: `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo`
- **Source**: `MeteoraAg/dlmm-sdk` commit `1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1` (`lb_clmm` IDL `v0.12.0`)
- **Supported Swap Variants**: `swap`, `swap2`, `swap_exact_out`, `swap_exact_out2`, `swap_with_price_impact`, `swap_with_price_impact2` (handles both direct and Jupiter/aggregator inner-CPI invocations while deduplicating dual `Swap`/`Swap2` Anchor `event_cpi` emissions per invocation).

## Key Environment Variables (`backend/.env.example`)

All RPC URLs and CoinGecko keys stay strictly server-side:

| Variable | Description | Default / Example |
|---|---|---|
| `HOST` / `PORT` | Axum bind host/port | `0.0.0.0` / `3000` |
| `FRONTEND_UPSTREAM` | Next.js origin reverse-proxied for non-API routes | `http://127.0.0.1:3001` |
| `CORS_ORIGIN` | Allowed browser origin for the frontend | `http://localhost:3000` |
| `DATABASE_URL` | SQLite file URI (WAL auto-enabled) | `sqlite://data/orderblock.db?mode=rwc` |
| `SOLANA_CLUSTER` | Cluster label in event keys | `mainnet-beta` |
| `SOLANA_COMMITMENT` | Block commitment level | `finalized` (or `confirmed`) |
| `SOLANA_HTTP_URL` | JSON-RPC endpoint (`maxSupportedTransactionVersion: 1`) | `https://api.mainnet-beta.solana.com` |
| `SOLANA_HTTP_URLS` | Comma-separated JSON-RPC endpoints for round-robin pooling & failover | `""` |
| `SOLANA_WS_URL` | Solana WebSocket `logsSubscribe` endpoint | `wss://api.mainnet-beta.solana.com` |
| `SOLANA_WS_URLS` | Comma-separated WebSocket endpoints rotated on reconnect | `""` |
| `HELIUS_API_KEYS` | Comma-separated Helius API keys auto-expanded for HTTP & WS pooling | `""` |
| `BACKFILL_HOURS` / `BACKFILL_BASELINE_MINUTES` | Contiguous historical coverage target plus baseline (minutes) | `6` / `15` |
| `RPC_MAX_CONCURRENCY` | Maximum concurrent RPC requests allowed per endpoint | `2` |
| `RPC_MIN_INTERVAL_MS` | Minimum interval (ms) between RPC requests per endpoint | `350` |
| `RPC_GLOBAL_MAX_RPS` | Optional aggregate requests/sec cap across all RPC endpoints | `""` |
| `RPC_DAILY_CREDIT_BUDGET` | Optional daily RPC request cap (pauses historical backfill when reached) | `""` |
| `DB_RETENTION_HOURS` | Hours of swap/quote/block history retained in SQLite | `max(BACKFILL_HOURS + 2, 8)` |
| `WS_BATCH_INTERVAL_MS` | Maximum delay for coalescing dirty WebSocket snapshots | `50` |
| `COINGECKO_PLAN` | `pro` or `demo` | `pro` |
| `COINGECKO_BASE_URL` | CoinGecko v3 API base URL | `https://pro-api.coingecko.com/api/v3` |
| `COINGECKO_API_KEY` | Server-only CoinGecko key (sent via `x-cg-pro-api-key` or `x-cg-demo-api-key`) | `""` |
| `MIN_LIQUIDITY_USD` | Eligibility liquidity floor | `5000` |
| `MIN_SWAPS_WINDOW` | Minimum window swap floor | `2` |
| `QUOTE_FRESHNESS_SECS` / `BASELINE_FRESHNESS_SECS` | Quote and baseline freshness thresholds (seconds) | `900` / `1800` |

## Schema & Migrations

Migrations in `backend/migrations/` run on startup via `sqlx::migrate!()`.

- `pools`, `mints`, `swaps` (unique `(cluster, signature, instruction_path, event_ordinal)`), `quote_history`, `ingest_checkpoints`, `pending_signatures`, `unknown_variants`, `market_blocks`, and `slot_gaps`.

## Endpoints

- `GET /health` — Backend health, decoder revisions, ingest telemetry, readiness, metrics, and provider stats. `metrics` includes `slotsFetched` / `slotsRetried` / `slotsAbandoned`, plus bounded `venueDecoderCapture` entries (`decodedSwaps`, `unknownVariants`, `decodedVsUnknownRatio`). The ratio is `decodedSwaps / (decodedSwaps + unknownVariants)` over observed activity and is not an external ground-truth swap-volume ratio.
- `GET /ready` — Readiness probe returning HTTP `200` when ready or `503` with failing reasons (for example `coverage_incomplete` while initial backfill is in progress).
- `GET /api/v1/admin/summary?window=5m` — Operational summary across `"all"` and all 17 DEX brands, RPC keys, gap metrics, and SQLite size.
- `GET /api/v1/markets` — Program registry and tab labels.
- `GET /api/v1/global` — CoinGecko global market strip (provider-wide aggregates, separate from locally decoded flow).
- `GET /api/v1/snapshot?market=all&window=1h&ranking=gainers` returns a combined snapshot. Use `market=orca`, `market=meteora`, or a venue ID from the registry to filter it. Callers that omit `market` receive Meteora.
- WebSocket subscriptions accept the same `market` filter. Token inspection inherits the active subscription's market.
- `GET /ws` — Same-origin WebSocket (`subscribe`, `inspect`, `ping` -> `snapshot`, `delta`, `trades`, `detail`, `heartbeat`, `resync_required`).

## Tests

Run from `backend/`:

```bash
cargo fmt --check
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
```
