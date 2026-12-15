# Measured benchmarks and live demo health

All samples were taken on **15 December 2026 (UTC)**. Numbers are measurements, not projections. Raw sample JSON is retained locally during verification and summarized here.

## Pre-deploy local smoke test (real providers, throwaway SQLite)

Configuration: current `main` debug binary, three healthy Helius HTTP/WS endpoints, CoinGecko Pro, `RPC_GLOBAL_MAX_RPS=18`, `RPC_MAX_CONCURRENCY=4`, `RPC_MIN_INTERVAL_MS=100`, `SOLANA_COMMITMENT=finalized`, daily budget cap 300 for the test only, `SKIP_SEED_PROGRAM_ACCOUNTS=true`, empty database.

| Metric (0–20s) | Value |
|---|---:|
| WebSocket connected | true |
| Latest covered block age | 2–3 s |
| RPC requests | 297 (≈14.9 req/s) |
| RPC failures | 0 |
| RPC throttles | 0 |
| Endpoint request split (throttles) | 92 (0), 105 (0), 100 (0) |
| CoinGecko requests / failures | 72 / 0 |
| Swaps retained | 9,550 |
| `swapsRetained` growth | 1,244 → 9,550 |
| `pricedFraction` (5m, all markets) | **0.9712** |
| `venueVolumeUsd` (5m, all markets) | **$809,811.63** |
| `totalExecutions` / `uniqueSignatures` | 8,172 / 7,120 |
| Breadth (eligible sample) | 70 advancing, 32 declining, 250 eligible, 241 excluded |
| Rows / tape | 40 / 40 |
| Readiness | `partial`; only reason `coverage_incomplete` (backfill just started) |

Venue sample observed in the 5m snapshot: `pumpswap`, `damm_v2`, and `orca_whirlpool` among the top rows/tape items, confirming the multi-venue decoder path and pricing path both ran.

## Production deployment sample

Measured live against `https://api.specter.kreyon.in` on **15 December 2026, 13:42–13:44 UTC**, on the restarted `90f0707` container with a **fresh SQLite database**. Backfill/coverage was still in progress during every sample. Values are direct observations; derived spans are labeled.

### Live backend snapshot

Configuration observed in `/health` at 13:42:00 UTC: `status=ok`, `commitment=finalized`, `coverageStatus=partial`, `backfillComplete=false`, `wsConnected=true`, `uptimeSecs=127`, 3 RPC endpoints, no throttles/failures.

| Metric | Value |
|---|---:|
| HTTP status / `commitment` | **200 / `finalized`** |
| `coverageStatus` / `backfillComplete` | **`partial` / false** |
| `lastBlockAgeSecs` | 80 s (max threshold 120 s) |
| `swapsRetained` | 39,851 |
| `pricedFraction` (5m, all markets) | **0.9482** |
| `venueVolumeUsd` (5m, all markets) | **$948,480.08** |
| `totalExecutions` / `uniqueSignatures` | 10,419 / 8,515 |
| Rows / tape | 40 / 40 |
| Breadth (5m warm sample) | 72 advancing, 36 declining, 225 eligible, 366 excluded, 591 observed |
| Readiness | `ready=false`; initial reasons `coverage_incomplete` and `unresolved_slots`; `unresolvedSlots=90` |

Warm snapshot request (`/api/v1/snapshot?market=all&window=5m&ranking=gainers`): HTTP 200, TTFB 1.22 s, total 2.53 s. Observed venues in the warm snapshot: `damm_v1`, `damm_v2`, `dbc`, `dlmm`, `dlmm_pro`, `orca_whirlpool`, `pumpswap`, `raydium_cpmm`.

REST latency after warm (5 curl runs per endpoint, concurrently with the 5 s monitor poll; seconds):

| Endpoint | HTTP codes | TTFB min / median / max | Total min / median / max |
|---|---:|---:|---:|
| `/health` | 200 × 5 | 0.956 / 0.978 / 1.137 | 0.958 / 0.978 / 1.138 |
| `/ready` | 503 × 5 | 0.921 / 0.938 / 1.093 | 0.921 / 0.939 / 1.093 |
| `/api/v1/snapshot` 5m gainers | 200 × 5 | 0.963 / 1.047 / 1.617 | 2.239 / 2.459 / 3.785 |
| `/api/v1/snapshot` 1h gainers | 200 × 5 | 1.028 / 1.282 / 4.222 | 2.409 / 3.244 / 5.836 |

The `/ready` 503 body was `{"ready":false,"reasons":["coverage_incomplete"],"lastBlockAgeSecs":48,"maxLastBlockAgeSecs":120,"unresolvedSlots":0,"oldestGapAgeSecs":null}`. Snapshot TTFB stayed around 1 s while total response time was 2.2–5.8 s, so the remaining time is response transfer/serialization; this probe did not isolate a before/after cache speedup because even the first warm call completed in 2.53 s.

WebSocket probe (`wss://api.specter.kreyon.in/ws`, subscribe `market=all`, `window=5m`, `ranking=gainers`), timings measured from script start over the public network:

| WS event | Timing / value |
|---|---:|
| Socket open | 2,002 ms |
| First snapshot frame | 3,900 ms (1.90 s after open, derived) |
| First `trades` frame | 4,207 ms |
| First `heartbeat` frame | 2,008 ms |
| First `delta` frame | 5,122 ms |
| Frames during 15 s probe | 4 `delta`, 21 `trades` |
| Snapshot contents | `subscriptionId=sub-1`, 40 rows, 6 cards, 40 tape, `seq=1120`, `completeness=partial` |
| Snapshot values | `totalExecutions=51298`, `pricedFraction=0.9552`, `venueVolumeUsd=$4,109,788.91`, `swapsRetained=55046`, `coverageStart=1797341942` |

### Sustained sample

90 s monitor (`/tmp/ob_prod_monitor.py` with 5 s interval); 18 samples over 85.6 s wall time, zero sample errors. All samples reported `status=ok`, `commitment=finalized`, `coverageStatus=partial`, `wsConnected=true`, `backfillComplete=false`, `pendingCount=0`, and 40 rows / 40 tape.

| Metric (monitor window) | Value |
|---|---:|
| `swapsRetained` | **43,749 → 94,108** (+50,359) |
| Coverage span (`lastCoveredBlockTime - coverageStartTime`) | **103 s → 305 s** (about 5.1 min; coverageStart moved backward from 1797341944 to 1797341860) |
| `lastBlockAgeSecs` | 83 → 51; min 25, median 43.5, max 83 |
| RPC requests | 1,304 → 2,216 (**+912** in 85.6 s, ≈10.7 req/s derived) |
| RPC failures / throttles | **0 / 0** across all samples |
| Endpoint request deltas (failures, throttles) | rpc#1 416→741 (+325; 0, 0), rpc#2 445→751 (+306; 0, 0), rpc#3 443→724 (+281; 0, 0); none in cooldown |
| CoinGecko requests / failures | 222 → 453 (+231) / **0** |
| `queueAgeMs` | 20,831 → 5,945; min 560, median 4,981, max 20,831 |
| `pricedFraction` (5m, all markets) | 0.9532 → 0.9597; min 0.9532, median 0.9571, max 0.9598 |
| `venueVolumeUsd` (5m, all markets) | **$3,107,267.63 → $6,253,684.66**; median $5,308,019.07, max $6,323,835.38 |
| `totalExecutions` / `uniqueSignatures` | 38,501 → 80,794 / 31,665 → 66,623 |
| `poolsKnown` / `mintsKnown` | 345,782 → 346,550 / 2,823 → 4,119 |
| Breadth (first → last) | 68 advancing / 43 declining / 540 eligible / 614 excluded → 197 / 115 / 734 / 814 (1,548 observed) |
| Readiness | `ready=false` in every sample; reasons went from `["coverage_incomplete","unresolved_slots"]` to `["coverage_incomplete"]`; `unresolvedSlots` 71 → 4 → 0; `oldestGapAgeSecs` 78 → 73 → null |

Observed venues across monitor samples: `damm_v1`, `damm_v2`, `dbc`, `dlmm`, `dlmm_pro`, `orca_whirlpool`, `pumpswap`, `raydium_amm_v4`, `raydium_cpmm`, `raydium_launchlab`. Top rows in the final sample: `Adam` (+775,260.13%, $1,222.36, 14 swaps, `pumpswap`), `BEAT` (+67,626.69%, $7,223.15, 123 swaps, `pumpswap`), `Dogimus` (+80.02%, $192,401.49, 1,893 swaps, `damm_v2`). Final tape sample: `DOGIMUS->SOL` $68.87 on `pumpswap` and `SOL->USPR` $0.0138 on `pumpswap`, both at blockTime 1797342199. Final queue depths: `pendingSignatures=0`, `liveBlocks=0`, `backfillBlocks=61`, `unresolvedSlots=0`, `metadata=1`.

The `/ready` 503 is therefore due to ongoing contiguous backfill (`coverage_incomplete`), not an outage: coverage was actively growing from ~103 s to ~305 s, swaps were being retained and priced, and RPC/CoinGecko showed zero failures or throttles. This sample does **not** show full 6.5 h coverage; that remains unverified until backfill and readiness complete.

## Soak monitor tooling

[`scripts/soak-monitor.mjs`](../scripts/soak-monitor.mjs) polls `/health`, `/ready`, and periodic 5m snapshots and writes NDJSON plus a Markdown summary covering RPC throttles/failures/cooldowns, daily budget, coverage span, swap growth, readiness reasons, snapshot latency, and venue-capture counters. A 60 s validation run on 15 December 2026 at 15:53 UTC verified its timeout/error reporting while the production backend container was restarting; every probe returned a network timeout, so that run produced no valid health samples and no new metrics are claimed here. A later pre-outage probe at about 15:31 UTC had returned `/health` 200, `/ready` 503, and a 5m snapshot 200 with 40 rows/40 tape items in 2.196 s total; then production went into a container crash loop during sustained backfill before a longer soak could run and was later recovered on a fresh DB file. The 90 s sustained sample above remains the latest valid production monitor window; see `TODO.md` for the open restart-investigation follow-up.

## Independent capture spot check

On **15 December 2026 UTC**, [`scripts/check-capture-ratio.mjs`](../scripts/check-capture-ratio.mjs) compared local decoded swaps from a local SQLite DB against CoinGecko Pro on-chain trades (independent public index) for two sample windows. Counts are unique `(pool, signature)` pairs; `captureRatio = matchedSignatures / externalCount` for the sample window only.

| Pool / venue | Sample window (UTC) | Local swaps | External trades | Matched | External-only | Local-only | Ratio notes |
|---|---|---:|---:|---:|---:|---:|---|
| Raydium CLMM `CahBYBuY5t1f1rBqrHLNkzJjmEeDjHhrmBCtbtmVwEum` | 15:33:40–15:34:40 | 42 | 42 | 42 | 0 | 0 | **100.00%**; local slots complete (280/280, 0 gaps) |
| PumpSwap `Hp7LWFBoQy9H7UQUmpFc9srnwZDR9xatDyZ9pT4mrV38` | 15:39:34–15:40:34 | 64 | 237 | 64 | 173 | 0 | **27.00%**; all 64 local swaps matched, but local DB had 194 pending slot gaps and ~30% slot coverage during a debug-ingestion slowdown |

The first row checks decoder/trade agreement when slots are fully captured. The second shows that capture ratio is a pipeline metric: missing slots reduce external recall even when every decoded local swap matches. Two external pages (600 rows) were scanned per sample and the window start was reached without truncation. These are small-sample spot checks, not global network, volume, or per-instruction coverage.

## Venue coverage

- Registry: **30 program addresses** across **17 venue brands** in [`backend/src/venues.rs`](../backend/src/venues.rs).
- Decoder evidence: finalized transaction fixtures in [`backend/tests/fixtures/dex_replay/`](../backend/tests/fixtures/dex_replay/) plus replay tests in [`backend/tests/dex_replay.rs`](../backend/tests/dex_replay.rs) and per-venue decoder tests.
- Coverage is **partial by variant and route**; see [solana-dex-coverage.md](solana-dex-coverage.md) for per-brand evidence and caveats.

## What these numbers do and do not prove

- The local smoke test proves the current binary can ingest fresh finalized blocks, price swaps with the configured CoinGecko key, and serve non-empty rows/tape/breadth with zero throttles over 20 seconds.
- It does not prove 30–60 minute steady-state behavior, full 6.5h contiguous backfill convergence, crash recovery, or daily credit cost. Those require the sustained soak described in [production-audit-2026-12-14.md](production-audit-2026-12-14.md).
- Latency here is block age / queue age and request throughput from `/health`; it is not an end-to-end p95 latency benchmark under concurrent browser load.
