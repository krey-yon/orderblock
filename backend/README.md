# orderblock-backend

Rust Axum, Tokio, and SQLite (WAL) backend for **Solana mainnet markets**. It indexes Meteora and Orca, including both Whirlpool deployments, both legacy Orca Token Swap programs, and Wavebreak.

## Market Data Path

`src/ingest/` fetches finalized blocks, decodes program events, prices swaps, and commits them to SQLite. `src/analytics/` owns rolling windows, rankings, and token detail. `src/market.rs` shares one ranked snapshot per market, window, and ranking across REST and WebSocket clients until the next market write. Search filters the shared ranked rows. Token detail reuses the most-traded ranking for its window.

`pnpm start:terminal` builds and runs the optimized Rust binary alongside the production Next.js frontend. Build the frontend first with `pnpm build`.

`src/venues.rs` supplies the program registry, market identifiers, and UI catalog. A registry change triggers historical replay under a fresh coverage checkpoint. The API reports partial coverage while the retained finalized blocks have gaps.

## Verified Meteora DLMM Decoder Revision

- **Program ID**: `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo`
- **Source**: `MeteoraAg/dlmm-sdk` commit `1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1` (`lb_clmm` IDL `v0.12.0`)
- **Supported Swap Variants**: `swap`, `swap2`, `swap_exact_out`, `swap_exact_out2`, `swap_with_price_impact`, `swap_with_price_impact2` (handles both direct and Jupiter/aggregator inner-CPI invocations while deduplicating dual `Swap`/`Swap2` Anchor `event_cpi` emissions per invocation).

## Environment Variables (`backend/.env.example`)

All RPC URLs and CoinGecko keys stay strictly server-side:

| Variable | Description | Default / Example |
|---|---|---|
| `HOST` / `PORT` | Axum bind host/port | `0.0.0.0` / `3000` |
| `FRONTEND_UPSTREAM` | Next.js origin reverse-proxied for non-API routes | `http://127.0.0.1:3001` |
| `DATABASE_URL` | SQLite file URI (WAL auto-enabled) | `sqlite://data/orderblock.db?mode=rwc` |
| `SOLANA_CLUSTER` | Cluster label in event keys | `mainnet-beta` |
| `SOLANA_HTTP_URL` | Finalized JSON-RPC endpoint (`maxSupportedTransactionVersion: 1`) | `https://api.mainnet-beta.solana.com` |
| `SOLANA_HTTP_URLS` | Comma-separated JSON-RPC endpoints for round-robin pooling & failover | `""` |
| `SOLANA_WS_URL` | Solana WebSocket `logsSubscribe` endpoint | `wss://api.mainnet-beta.solana.com` |
| `SOLANA_WS_URLS` | Comma-separated WebSocket endpoints rotated on reconnect | `""` |
| `HELIUS_API_KEYS` | Comma-separated Helius API keys auto-expanded for HTTP & WS pooling | `""` |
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

## Schema & Migrations

Migrations in `backend/migrations/` run on startup via `sqlx::migrate!()`.

- `pools`, `mints`, `swaps` (unique `(cluster, signature, instruction_path, event_ordinal)`), `quote_history`, `ingest_checkpoints`, `pending_signatures`, `unknown_variants`, and `market_blocks`.

## Endpoints

- `GET /health` — Backend health, decoder revision, provider stats, and live ingest telemetry.
- `GET /ready` — Readiness probe returning HTTP `200` when ready or `503` with failing reasons.
- `GET /api/v1/admin/summary?window=5m` — Operational summary across `"all"` and all 17 DEX brands, RPC keys, gap metrics, and SQLite size.
- `GET /api/v1/markets` returns the program registry and tab labels.
- `GET /api/v1/snapshot?market=all&window=1h&ranking=gainers` returns a combined snapshot. Use `market=orca`, `market=meteora`, or a venue ID from the registry to filter it. Callers that omit `market` receive Meteora.
- WebSocket subscriptions accept the same `market` filter. Token inspection inherits the active subscription's market.
- `GET /ws` — Same-origin WebSocket (`subscribe`, `inspect`, `ping` -> `snapshot`, `delta`, `trades`, `detail`, `heartbeat`, `resync_required`).

## Tests

```bash
cargo clippy --offline --all-targets -- -D warnings
cargo test --offline
```
