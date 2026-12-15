# Hackathon submission checklist

Status verified on **15 December 2026 (UTC)** against the repository, GitHub Actions, Coolify API, and live HTTP/WebSocket checks (13:40–14:54 UTC, including TODO-sweep deployments). Anything marked **operator** needs a human decision or external account access that this repository cannot verify.

## Critical blockers from the audit

| Item | Status | Evidence / action |
|---|---|---|
| Stale data | **Fixed and verified live** | Coolify deployment `zez02idcvzmwooie0ix7cnby` of commit `90f0707` finished healthy at 13:40:26 UTC and serves JSON from `https://api.specter.kreyon.in/health` (HTTP 200, `status=ok`, `commitment=finalized`, `wsConnected=true`). During the 90 s live sample, `swapsRetained` grew 43,749 → 94,108, live block age was 25–83 s (median 43.5 s), and 10 venues appeared in 5m snapshots; see [benchmarks.md](benchmarks.md). Earlier `90f0707` rollouts failed healthcheck while the prior container was crash-looping on the old SQLite volume, so the app was stopped and `DATABASE_URL` was pointed at a fresh `/app/data/orderblock-live.db` before this successful deploy. |
| RPC throttling | **Fixed and verified live** | Three-endpoint Helius pool with `RPC_GLOBAL_MAX_RPS=18`, `RPC_MIN_INTERVAL_MS=100`, `RPC_MAX_CONCURRENCY=4`, `RPC_DAILY_CREDIT_BUDGET=250000`. During the 85.6 s live monitor window: +912 requests at ≈10.7 req/s across rpc#1/#2/#3 (+325/+306/+281), **0 failures, 0 throttles**, none in cooldown. Local 20 s smoke: 297 requests, 0 failures/throttles. |
| Broken pricing | **Fixed and verified live** | `COINGECKO_API_KEY` and `COINGECKO_PLAN` are set in Coolify env; live 5m `pricedFraction` ranged **0.9482–0.9598** (local smoke 0.9712) and live 5m priced volume was **$3.11M → $6.25M** in the monitor window. CoinGecko made +231 requests with **0 failures** during the sample. |
| Incomplete ingestion | **In progress by design; live backfill running** | Live `/ready` returns **HTTP 503 JSON** with `coverage_incomplete`; hot-path readiness also reports `last_block_stale` / `unresolved_slots` during provider cooldown bursts, and the 90 s monitor coverage span grew **103 s → 305 s** (about 5.1 min). Full 6.5 h contiguous coverage is not yet complete and remains open to verify; `/ready` stays 503 until backfill catches up and the window is gap-free. |
| Outdated deployment | **Fixed** | Coolify `orderblock-backend` (`sopdfl2xjgaxrbz48plokj9i`) deployment `3qkqk4bcuqpqi240hqcjgvpr` (`status=finished`, finished 14:51:32 UTC) runs commit `7f140db`. Live backend `https://api.specter.kreyon.in/health` returns HTTP 200 JSON with the new slot and per-venue telemetry fields; `/api/v1/snapshot?market=all&window=5m&ranking=gainers` returns 200 (warm 5m total 2.17 s, 40 rows / 40 tape) and `/ready` returns 503 expected JSON. Vercel production `https://orderblock-puce.vercel.app/` returns HTTP 200 and its `/health` proxy returns HTTP 200 backend JSON; `/?fixture=1` was verified in production with banner, 32 fixture tiles, virtualized tape, and inspector. |
| Unpushed work | **Fixed** | All release files and the follow-up TODO sweep are committed and pushed to `origin/main` on top of `8a17fc1` (including `17e87c1` for the TODO sweep and `7f140db` for the snapshot cache cancellation fix). Backend runtime deployed from `7f140db`. |
| CI failure (`ws.rs:446`) | **Fixed** | GitHub Actions run `49497924384` for `90f0707` is `completed/success`; runs `49554834940` (`8a17fc1`), `49561035465` (`17e87c1`), and `49562833890` (`7f140db`) are also green with both `Rust Backend` and `Next.js Frontend` jobs passing. Local verification on the TODO-sweep tree: frontend `pnpm lint`, `pnpm typecheck`, `pnpm test` (13/13), `pnpm build` passed; backend `cargo fmt --check`, strict Clippy, and 87 tests passed. |
| Broken setup (`backend/.env.example`) | **Fixed** | `.gitignore` unignores `.env.example`; `backend/.env.example` is tracked with empty secret placeholders and safe RPC defaults. |
| Docker networking (localhost WS) | **Fixed in source; full-stack smoke test blocked** | Removed build-time `NEXT_PUBLIC_WS_URL`; container serves UI/API/WS same-origin on port 3000. Entrypoint runs backend on 3000 and Next on 8080 with proxy; both Dockerfiles now install `curl` + `wget` alongside the curl `HEALTHCHECK`. Docker daemon is unavailable on this host, so `docker compose up --build` still needs a smoke test on a Docker host. |

Coolify config truth (application `sopdfl2xjgaxrbz48plokj9i`, observed around the successful deploys): `build_pack=dockerfile`, `git_branch=main`, `git_commit_sha=HEAD`, `base_directory=/backend`, `dockerfile_location=/Dockerfile`, `ports_exposes=3000`, `health_check_enabled=false` so Coolify uses the Dockerfile's custom healthcheck (`curl -sf http://127.0.0.1:3000/health`). Coolify's default HTTP healthcheck had previously failed because the runtime lacked `wget`; the tracked Dockerfiles now install both `curl` and `wget`. Runtime `DATABASE_URL` points to `sqlite:///app/data/orderblock-live.db?mode=rwc` on the persistent `/app/data` volume. Before the `7f140db` rollout the previous SQLite file had grown to 1.2 GB plus a 1.6 GB WAL, making restarts take longer than the healthcheck window; the busy DB files were preserved as `*.busy` and a fresh file started, after which the deployment became healthy and restored snapshot responses. Environment key names include `HELIUS`/`SOLANA_HTTP_URLS`, `SOLANA_WS_URLS`, `COINGECKO_API_KEY`, `COINGECKO_PLAN`, and RPC caps; values are not printed here.

## Submission essentials

| Item | Status | Notes |
|---|---|---|
| README rewritten around multi-DEX product | **Done** | Root [README.md](../README.md) covers product, architecture, setup, Docker, API, ops, docs; final commit pushed. |
| Architecture diagram | **Done** | Mermaid diagram in [README.md](../README.md). |
| Product screenshots | **Done** | Live captures in [`docs/screenshots/`](screenshots/): `terminal-desktop.png` (1440×900), `token-inspector.png` (1440×900), `trade-tape.png` (1440×900), `terminal-mobile.png` (780×1688, 390×844 @2x), `admin-readiness.png` (1440×900). |
| Signal calculations and data limitations explained | **Done** | [signals.md](signals.md) documents formulas, thresholds, and data limitations against code. |
| Verified throughput/latency/coverage benchmarks | **Measured samples done; long soak open** | [benchmarks.md](benchmarks.md) contains the local 20 s smoke test plus live production samples: warm 5m snapshot, REST latency (5 runs per endpoint), WebSocket timings, and a 90 s sustained monitor. These do not claim 30–60 min steady state or full 6.5 h coverage. |
| 2–3 minute product demo video | **Operator** | Script, pre-flight, and shot list in [demo-script.md](demo-script.md); screen recording/voiceover must be recorded by operator. |
| Reliable replay mode for live-feed outages | **Done for offline fixture preview; deployed** | `/?fixture=1` renders a complete deterministic client-side fixture with working window/ranking/market transforms, inspector, and tape, with no backend or WebSocket dependency, while keeping the `FIXTURE PREVIEW — NOT LIVE MAINNET DATA` banner. Covered by five `scripts/check-replay.mjs` tests, an offline SSR check, and a production browser check on `https://orderblock-puce.vercel.app/?fixture=1`. It is a static fixture preview, not recorded live mainnet flow; live mode still depends on backend availability with explicit stale/offline states. |
| Hackathon eligibility and rules | **Operator** | Confirm hackathon name, deadline, team eligibility, open-source license expectations, and required submission fields. No root `LICENSE` file is present yet; repository cannot verify external rules. |

## Improvements from the audit

| Item | Status | Notes |
|---|---|---|
| Decoder accuracy vs on-chain swaps | **Partially verified** | Per-venue finalized fixtures and replay tests; see [solana-dex-coverage.md](solana-dex-coverage.md). Continuous random-sample validation is still a follow-up. |
| Sustained ingestion and gap recovery test | **Local 20 s + live 90 s samples verified; long soak open** | Local smoke: 9,550 swaps retained, 0 RPC failures/throttles. Live 90 s monitor: +50,359 swaps retained, 0 RPC/CoinGecko failures, coverage span 103 s → 305 s, unresolved slots cleared to 0. A 30–60 minute soak and full 6.5 h backfill convergence remain to be run. |
| Mobile usability and reconnect behavior | **Screenshot captured; device pass recommended** | `terminal-mobile.png` captured at 390×844; desktop/mobile states and reconnect tests are covered by frontend tests, but a manual mobile device pass is recommended before submission. |
| Prevent unlimited database growth | **Implemented** | `DB_RETENTION_HOURS=8` retention prune in batches + migration dropping unused swap indexes + backup script. Confirm disk trend during soak. |
| Trade-stream and synchronization tests in CI | **Done** | `pnpm test` runs signals, terminal sync, and trade-stream tests (8 passing); CI for `90f0707` (run `49497924384`) is green on both jobs. |
| Repository hygiene (optional follow-up) | **Known leftover** | 279 pre-existing tracked files under `output/` are unrelated prior artifacts despite `/output/` in `.gitignore`; they are not referenced by the app or docs. Untrack them separately if a minimal repository is required. |

## Release verification commands

```bash
pnpm lint
pnpm typecheck
pnpm test
pnpm build
cd backend && cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test
gh run list --repo krey-yon/orderblock --limit 5 --json databaseId,headSha,status,conclusion,displayTitle
curl -sS -w '\nHTTP %{http_code}\n' https://orderblock-puce.vercel.app/
curl -sS -w '\nHTTP %{http_code}\n' https://orderblock-puce.vercel.app/health
curl -sS -w '\nHTTP %{http_code}\n' https://api.specter.kreyon.in/health
curl -sS -w '\nHTTP %{http_code}\n' https://api.specter.kreyon.in/ready
```

Notes: `/ready` returns HTTP 503 with `coverage_incomplete` while backfill is progressing; that is expected, not a regression, so the curl commands print status and body instead of using `-f`. Before debugging application responses, check Coolify deployment status for app `sopdfl2xjgaxrbz48plokj9i`; if the latest deployment is failed or in progress and the proxy returns HTTP 503 "Site not available", wait for or fix the deployment first.
