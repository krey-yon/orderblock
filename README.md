# OrderBlock — Solana Multi-DEX Order-Flow Terminal

A read-only Solana mainnet trading terminal that decodes finalized swaps directly from **30 DEX program addresses across 17 venue brands**, prices them from quote assets in USD, and streams ranked market flow, token detail, and a live trade tape to a Next.js UI. No wallet, custody, or execution code is included.

- **Live demo:** https://orderblock-puce.vercel.app
- **Backend health / readiness:** https://api.specter.kreyon.in/health and https://api.specter.kreyon.in/ready
- **Decoder coverage evidence:** [docs/solana-dex-coverage.md](docs/solana-dex-coverage.md)
- **Signal formulas and limitations:** [docs/signals.md](docs/signals.md)
- **Measured benchmarks:** [docs/benchmarks.md](docs/benchmarks.md)

## Why it is different

Most Solana dashboards show either a single venue or provider-supplied aggregates. OrderBlock does the decode locally from finalized blocks and makes the data pipeline observable:

- **Multi-venue from one index.** Meteora (DLMM, DAMM v2/v1, DLMM Pro, DBC), Orca (Whirlpool, immutable Whirlpool, Token Swap V1/V2, Wavebreak), Raydium (AMM v4, CPMM, CLMM, LaunchLab, Stable), PumpSwap, Manifest, Byreal, HumidiFi, ZeroFi, PancakeSwap, MetaDAO, Hadron, Jup Lend, Omnipair, Saros AMM/DLMM, FluxBeam, Dexlab, and DefiTuna. Market tabs switch between All Markets and brands; the dock and inspector filter the same shared snapshot store.
- **Scoped decoders with replay fixtures.** Swaps are attributed only when instruction data and invocation-scoped token movements agree; failed transactions, deposits, withdrawals, and unsupported routes are excluded. Fixture replay tests cover every newly added venue.
- **Honest pricing and coverage.** `pricedFraction`, `completeness`, `readiness.reasons`, unresolved gap counts, endpoint throttle counters, and per-second stale-age chips are exposed in the API and UI. Broken pricing or stale ingestion is visible, not hidden behind fake values.
- **Resilient ingestion.** Live finalized blocks are prioritized; missed or failed slots enter a retry ledger with backoff; historical backfill walks newest-to-oldest; an RPC round-robin pool enforces per-endpoint cooldown, aggregate rate limits, and an optional daily request budget; CoinGecko quote history is persisted and warmed across restarts.
- **Complete UI state handling.** Loading skeletons, empty-window and empty-venue panels, stale and disconnected states, partial/offline tape banners, rolling-window stale states, command/search states, SSR skeleton fallback, mobile offline banner, reduced-motion support, and explicit retry actions keep the terminal truthful during outages. A deterministic offline fixture preview at `/?fixture=1` renders populated controls, inspector, and virtualized tape without backend or WebSocket dependencies, always labeled `FIXTURE PREVIEW — NOT LIVE MAINNET DATA`.
- **Operational surface.** `/health` (liveness + detailed telemetry, including `slotsFetched`/`slotsRetried`/`slotsAbandoned` and per-venue `venueDecoderCapture` decoded-vs-unknown ratios), `/ready` (HTTP 503 with reasons until coverage is current), `/api/v1/admin/summary` (per-brand inventory, RPC/CoinGecko counters, metrics, SQLite size), SQLite WAL retention pruning, and a verified `VACUUM INTO` backup script.

```mermaid
flowchart LR
  SOL[Solana finalized blocks] -->|logsSubscribe wakeups + JSON-RPC pool| ING[Rust ingest pipeline]
  CG[CoinGecko Pro quote history + DEX catalog] --> PR[Pricing engine]
  ING --> DEC[17-venue scoped decoders]
  DEC --> PR
  PR --> DB[(SQLite WAL\nswaps, quotes, pools, blocks, gaps)]
  DB --> AN[Rolling windows\nbreadth, microstructure, sparklines]
  AN --> MS[Shared snapshot cache\nREST + WebSocket deltas]
  MS --> UI[Next.js 16 terminal\nReact 19 · TanStack]
  UI --> WEB[Desktop + mobile browsers]
```

## Product tour

- **Market stage:** top tiles/cards ranked by gainers, losers, volume, or sellers across the selected market and rolling window (`5m`, `15m`, `1h`, `6h`).
- **Flow breadth:** advancing/declining/eligible counts and venue buy share for the selected window; global market strip from CoinGecko shows provider-wide aggregates separately.
- **Signal flags:** client-side composite ensemble with `TRAP`, `LATE`, `STRETCH`, and `CONF` flags computed from returns, volume, liquidity, VWAP stretch, and tape crowding; formulas in [docs/signals.md](docs/signals.md).
- **Token inspector:** reference-pool price, returns, VWAP, liquidity, venue mix, rolling-window comparisons, and recent swaps; mobile gets a bottom sheet.
- **Live trade tape:** WebSocket trade stream with size, USD value, venue, pool, tx links, flow flags, and its own loading/empty/offline states.
- **Admin observability:** `/admin` shows readiness, RPC endpoint pools, gap/coverage metrics, and per-brand inventory backed by `/api/v1/admin/summary`.
- **Search and keyboard:** `⌘K` token search and command palette over the loaded search universe.

## Quick start (local)

Prerequisites: Node 22+, pnpm 10 (`packageManager` pinned), Rust 1.92 toolchain, and a shell. SQLite is embedded via `sqlx`.

1. Configure server-only credentials:

```bash
cp backend/.env.example backend/.env
# Fill in COINGECKO_API_KEY and one of:
#   HELIUS_API_KEYS=key1,key2,key3      (expanded to HTTP + WS pools)
#   SOLANA_HTTP_URLS=... / SOLANA_WS_URLS=...  (explicit comma-separated pools)
```

`backend/.env.example` is committed and safe to copy; never commit `backend/.env`.

2. Start the unified terminal (Rust Axum backend on `0.0.0.0:3000` serving `/ws`, `/health`, `/ready`, `/api/v1/*`, and reverse-proxying the Next.js UI on `127.0.0.1:3001`):

```bash
./start.sh
# or: pnpm dev:terminal
```

Production mode after a frontend build:

```bash
pnpm build
START_MODE=prod ./start.sh
# or: pnpm start:terminal
```

Open **http://localhost:3000**.

With no valid credentials or an unreachable backend, the terminal renders its explicit empty/offline state instead of fabricated data.

## Docker

The full-stack image runs both services behind one same-origin public port. The browser derives the WebSocket URL from `location.host`; no build-time `localhost` WebSocket URL is baked in, so remote clients work.

```bash
docker compose up --build
# open http://localhost:3000  (UI, /api/v1, /health, /ready, and /ws on one origin)
```

- Backend listens on internal port `3000` (public, reverse-proxying the UI); Next.js listens on internal port `8080`.
- SQLite data persists in the named volume `orderblock-data` mounted at `/app/data`.
- Credentials come from `backend/.env` via `env_file`, never from the image.
- `backend/Dockerfile` is the backend-only image used for the Coolify deployment at `api.specter.kreyon.in`.
- `docker-compose.yml` sets `SOLANA_COMMITMENT` to `confirmed` for fresher local demo windows; the backend default is `finalized`. Remove that override in `docker-compose.yml` to use the default.

## Configuration

See [backend/.env.example](backend/.env.example) and [backend/README.md](backend/README.md) for the full list. Key settings:

| Variable | Purpose |
|---|---|
| `SOLANA_HTTP_URLS`, `SOLANA_WS_URLS`, `HELIUS_API_KEYS` | RPC/WS endpoint pool (plural takes precedence; round-robin with failover) |
| `SOLANA_COMMITMENT` | `finalized` (default) or `confirmed` |
| `RPC_MAX_CONCURRENCY`, `RPC_MIN_INTERVAL_MS` | Per-endpoint concurrency and spacing |
| `RPC_GLOBAL_MAX_RPS` | Aggregate request cap across all endpoints |
| `RPC_DAILY_CREDIT_BUDGET` | Daily request cap; pauses historical backfill at 80%/100% warnings while live ingest continues |
| `BACKFILL_HOURS`, `BACKFILL_BASELINE_MINUTES` | Coverage window target (minimum 6h + baseline) |
| `DB_RETENTION_HOURS` | Swap/quote/block retention before periodic batch pruning |
| `COINGECKO_PLAN`, `COINGECKO_BASE_URL`, `COINGECKO_API_KEY` | Quote history, token metadata, and DEX catalog pricing |
| `MIN_LIQUIDITY_USD`, `MIN_SWAPS_WINDOW`, `QUOTE_FRESHNESS_SECS`, `BASELINE_FRESHNESS_SECS` | Eligibility, pricing freshness, and baseline thresholds |
| `CORS_ORIGIN` | Allowed browser origin for the deployed frontend |

## API and realtime interface

- `GET /health` — liveness plus decoder revisions, ingest telemetry, readiness, metrics, and provider counters (keys redacted; endpoint labels only).
- `GET /ready` — HTTP 200 when serving requirements hold, HTTP 503 with reasons otherwise (`coverage_incomplete`, `unresolved_slots`, `last_block_stale`, `websocket_disconnected`, etc.).
- `GET /api/v1/admin/summary?window=5m` — operational summary and per-brand inventory.
- `GET /api/v1/snapshot?market=all&window=1h&ranking=gainers` — projected ranked snapshot (`market` accepts `all`, brand IDs such as `orca`/`meteora`/`raydium`/`pumpswap`, or venue IDs from `/api/v1/markets`).
- `GET /api/v1/markets` — program registry and tab labels.
- `GET /api/v1/global` — CoinGecko global market strip.
- `GET /ws` — same-origin WebSocket: `subscribe`, `inspect`, `ping`; server sends `snapshot`, `delta`, `trades`, `detail`, `heartbeat`, and `resync_required` when a subscriber falls behind the trade buffer.

## Testing and CI

```bash
# Rust
cd backend
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test

# Frontend + Node tests
pnpm lint
pnpm typecheck
pnpm test          # signals + terminal sync + trade-stream (8 tests)
pnpm build
```

CI (`.github/workflows/ci.yml`) runs Rust formatting, Clippy with `-D warnings`, all 87 Rust tests, ESLint, TypeScript, the 13 frontend tests, and the production Next.js build.

## Operations

- **Readiness first.** Track `readiness.ready` and `readiness.reasons`; a partial terminal is usable while backfill catches up, but not "ready". The UI marks partial/stale/offline states.
- **RPC budgets.** Keep `RPC_GLOBAL_MAX_RPS` at or below your provider plan limit. Endpoint cooldowns trigger on HTTP 429, auth/quota errors, and JSON-RPC rate-limit codes; telemetry exposes per-endpoint requests/throttles/failures and whether an endpoint is in cooldown.
- **Gap recovery.** Failed live slots and deferred live backlog enter `slot_gaps` and are retried through the same bounded fetch pool with retry turns between live fetches. Retention prunes expired gaps and old swaps/quotes/blocks in batches.
- **Backups.** `scripts/backup-sqlite.sh <db> <backup-dir>` uses `VACUUM INTO` and verifies integrity plus swap/gap counts. Run one active ingester per database. Restore into an empty deployment and compare checkpoints/gap counts before switching traffic.

## Screenshots

![OrderBlock multi-DEX terminal desktop view](docs/screenshots/terminal-desktop.png)

Desktop terminal view (`docs/screenshots/terminal-desktop.png`). The demo walkthrough and shot list are in [docs/demo-script.md](docs/demo-script.md).

## Documentation

- [docs/solana-dex-coverage.md](docs/solana-dex-coverage.md) — 17 brands / 30 programs, scoped decoders, finalized sample evidence, and interpretation caveats.
- [docs/signals.md](docs/signals.md) — rolling windows, pricing, eligibility, breadth, microstructure flags, client signal ensemble, and data limitations.
- [docs/benchmarks.md](docs/benchmarks.md) — pre-deploy smoke-test and live production measurements (REST/WS latency, priced volume, RPC/CoinGecko health, and a 90 s sustained sample), plus venue coverage context.
- [docs/demo-script.md](docs/demo-script.md) — 2–3 minute product demo walkthrough and shot list.
- [docs/submission-checklist.md](docs/submission-checklist.md) — hackathon readiness checklist with verified vs operator-owned items.
- [docs/production-audit-2026-12-14.md](docs/production-audit-2026-12-14.md) — historical production review that drove this release.
- [backend/README.md](backend/README.md) — backend-specific architecture, schema, endpoints, and environment reference.

## Non-goals and known limitations

- No wallet connection, signing, order placement, custody, or trade execution; external links are informational only.
- Decoder coverage is partial by variant and route; see the coverage document for per-venue scope. Global CoinGecko stats and locally decoded Solana swaps have different scopes.
- Historical backfill of the full 6.5h contiguous window takes time after a cold start, bounded by RPC budgets; live windows populate first. Until the window is contiguous and gap-free, `/ready` returns HTTP 503 with `coverage_incomplete` (expected while backfill/gapless coverage is in progress) and the UI reports partial coverage.
- Long-tail tokens below liquidity/swap floors remain visible in rows/tape but are excluded from breadth and ranking priority.
- For demos or feed outages, `/?fixture=1` provides a deterministic offline fixture preview with a clear `FIXTURE PREVIEW — NOT LIVE MAINNET DATA` banner. It is static demo data, not recorded or live mainnet blocks; live mode still depends on the backend and configured providers.
