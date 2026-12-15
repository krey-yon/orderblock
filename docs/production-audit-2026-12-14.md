# Orderblock production review · 14 December 2026

**Hold the public launch until the indexer can demonstrate sustained coverage and recovery.** The current terminal can show recent trades while missing thousands of finalized blocks. Volume, rankings and returns over those intervals can change when the missing data arrives.

## What was measured

Three local HTTP samples on port 3000 reported 30 programs grouped into 17 brands. The running process was the earlier debug server, PID 87428. It started before the latest binary and environment changes. These measurements describe that process only.

| Sample | Latest block age | Unresolved slots | Live queue | Historical queue |
|---|---:|---:|---:|---:|
| 1 | 10 s | 5,115 | 31 | 64 |
| 2 | 9 s | 5,134 | 10 | 64 |
| 3 | 9 s | 5,150 | 26 | 64 |

Readiness was false throughout. A later read-only database check counted 5,587 gap records across the database. Mean fetch time was about 1,705 ms, enrichment 354 ms and write time 13 ms in the final sample. These are cumulative stage means, including historical work. They do not establish end-to-end percentiles or prove that the provider alone is the bottleneck.

### Follow-up on the restarted backend

A new process appeared during the review. Its health endpoint confirmed four HTTP endpoints. Five samples between 43 and 73 seconds of uptime showed 5,792 → 5,759 → 5,702 → 5,647 → 5,589 unresolved slots. This is a net reduction of 203 in 30 seconds. The server recorded 498 additional RPC attempts, or 16.6/s, with zero reported failures or throttles. Latest block age ranged from 9 to 12 seconds. Live queue depth ranged from zero to two and the historical queue stayed at 64. Readiness remained false. This short catch-up sample supports keeping the current settings for a controlled test. It cannot establish steady-state usage or monthly costs.

## Launch blockers

1. **Bound RPC usage across the pool.** Four distinct Helius HTTP URLs are configured. The scheduler in [ingest](../backend/src/ingest/mod.rs#L124) gives each six concurrent calls and 125 ms between starts. That permits 24 in flight and up to 32 starts/s. Four WebSocket URLs are used for reconnects. Verify which quotas these endpoints consume before expanding its use. The [Helius plans](https://www.helius.dev/pricing) list 10 RPC requests/s on Free and 50 on Developer. Endpoint count alone cannot establish plan or remaining credits. Add aggregate and per-provider rate limits, credit alerts and endpoint-level request, failure and throttle counters. Keep credentials out of telemetry.
2. **Prove gap recovery under sustained load.** [Live work older than five seconds](../backend/src/ingest/mod.rs#L1302) can be diverted into the retry ledger. Live traffic has priority, with a retry turn after eight live fetches when queued. Historical work can starve. Track arrivals, resolved gaps, expired gaps, oldest unresolved age and contiguous coverage separately. Reserve a measured share of throughput for recovery. If increasing fetch concurrency fills the enrichment queue, profile the sequential account lookups and switch to bounded, batched lookups. Preserve ordered, idempotent writes.
3. **Make deployment reproducible.** Important decoder modules, the gap migration, metrics, global route, frontend modules, fixtures and test scripts were untracked at review time. Include required source and migrations in the release commit and verify in a clean checkout. The tracked 24 MB root database is separate from the active backend database. Decide whether it is a fixture and exclude mutable runtime data from release artifacts. Add CI for build, formatting, lint, integration and replay tests.
4. **Make storage recoverable.** The live SQLite file reached roughly 602 MB with 450,529 swaps. [Pruning](../backend/src/ingest/mod.rs#L1904) covers blocks and gaps. Swap and quote history continue accumulating on disk. Set explicit archival and retention periods covering the longest replay and warm-start windows. Use a persistent mount at /app/data for the [backend container](../backend/Dockerfile#L21). Verify a consistent SQLite backup by restoring into an empty deployment and comparing checkpoints, gap counts and totals. Run only one active ingester per database.

## Correctness and operations

- **Readiness.** [Health](../backend/src/routes/health.rs#L127) always returns HTTP 200 and top-level ok. Monitor readiness.ready and its reasons. Separate liveness from a readiness endpoint that returns 503 when serving requirements fail. Distinguish a usable partial terminal from a fully indexed history. The [WebSocket loop](../backend/src/ingest/mod.rs#L1008) marks connected after sending subscription requests, even if a send failed. Verify acknowledgements and handle individual subscription rejections.
- **Market inventory.** [Admin](../src/app/admin/page.tsx#L5) hardcodes four options. The [terminal](../src/components/orderblock/orderblock-app.tsx#L45) falls back to the same four until discovery succeeds. Show catalog loading or retry status and use the same brand registry on both surfaces. Replace admin's recurring snapshot fan-out with one summary endpoint. Display unresolved slots, coverage span and per-brand activity. Zero pending signatures does not imply zero gaps.
- **Selection integrity.** The [snapshot guard](../src/components/orderblock/orderblock-app.tsx#L62) checks market only. Require matching window and ranking too, or keep prior labels until a matching response arrives. Test delayed, rejected and out-of-order subscriptions. Keep mobile inspector focus stable across feed updates.
- **Tape continuity.** [Live history](../backend/src/analytics/mod.rs#L80) evicts entries at 4,096 trades. The [delta path](../backend/src/routes/ws.rs#L341) can advance a subscriber past evicted trades without detecting the loss. Track the last evicted trade sequence and require resync for clients behind it. Test a burst larger than the buffer between publications.
- **DEX accuracy.** The [decoder inventory](solana-dex-coverage.md) documents partial variant support. Compare finalized transaction samples by signature and instruction path against decoded rows per brand. Track unknown variants, unpriced share and duplicates separately. Global market statistics and locally indexed Solana executions have different scopes.
- **Load testing.** [MarketState](../backend/src/market.rs#L39) invalidates all cached rankings on write and retains a read guard during ranking. Measure writer waits and snapshot latency with concurrent markets and windows. Profile mobile rendering before adding more animation. Test the [proxy](../backend/src/routes/proxy.rs#L73) under slow upstream responses and set explicit timeouts and streaming limits.

## Suggested release exercise

1. Verify the provider budget. Start a release-mode canary with a controlled aggregate request cap and an isolated database or restored copy. Confirm the expected endpoint count in health and only one active writer.
2. Sample health every 10 seconds for at least 30 minutes. Compare live arrival and commit rates, backlog slope, gap age, throttles, memory and disk growth. Require the existing backlog to shrink without expiring unresolved work. Continue until the configured history window is complete.
3. Simulate an interruption in staging. Require recovery without duplicate executions, missing parent links or wrong-window UI data. Verify an unavailable endpoint fails over and a slow client resynchronizes.
4. Run a full-day soak with representative concurrent terminal sessions. Require stable queues, no sustained throttling, a complete covered window and a daily credit projection within budget. Measure lag against the finalized head separately from wall-clock block age.

## Verification scope

Reviewed application source, configuration, startup, migrations, tests, market data paths, local health and SQLite state. No paid plan, provider dashboard, deployment infrastructure, full-day load test or restore exercise was verified. The audit did not change application configuration or restart the service.

The Next.js production build, typecheck, 57 Rust tests, six Node tests and git diff whitespace check passed. ESLint reported one React Compiler warning at stock-search.tsx line 85. Rust formatting checks failed in config.rs and ingest/mod.rs. Strict Clippy failed on eight findings including argument counts, collapsible conditions and test module placement. The initial sandboxed Next build stalled. Its retry outside the sandbox passed.
