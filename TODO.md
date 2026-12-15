# TODO

## Market / venue scope

- [ ] See [docs/solana-dex-coverage.md](docs/solana-dex-coverage.md) for the 17 supported brands / 30 program addresses and the per-brand variant/route caveats.
- [ ] Close the remaining long-tail decoder gaps listed in the coverage doc, confirming each program is active and adding swap-only replay fixtures per venue.

## RPC / ingest budget

- [ ] Upgrade the Helius plan when the current budget is no longer enough, then raise `RPC_GLOBAL_MAX_RPS`, `RPC_MIN_INTERVAL_MS`, and `RPC_MAX_CONCURRENCY` within the plan limits.
- [ ] Revisit backfill gating thresholds (`queue_age_ms > 5000` pause) once coverage is continuous.

## Decoder observability

- [ ] Record unknown instruction discriminators for Orca and Raydium (today only Meteora records them).
- [ ] Add `is_known_non_swap` lists for Orca and Raydium so unknown recording is not flooded by deposits, withdrawals and admin instructions.
- [ ] Add a transfer-balance fallback for Meteora venues whose amounts come only from CPI events.
- [ ] Handle Token-2022 transfer fees in DAMM v1 (`damm_v1.rs` only parses opcodes 3/12).

## Metrics

- [ ] Expose a per-venue capture ratio (local swaps vs public block swaps for the same slots) so gaps are measured, not audited by hand.
- [ ] Record slots fetched, slots retried and slots abandoned in ingest telemetry.

## UI

- [ ] Add a deterministic replay mode for live-feed outages (`?fixture=1` currently only shows the fixture banner).
- [ ] Virtualize the trade tape drawer before raising the 400-row cap further.
- [ ] Revisit the snapshot caps (40 rows, 40 tape items) once the feed is faster.
- [ ] Re-check the 55 % of mints excluded by `MIN_LIQUIDITY_USD` / `MIN_SWAPS_WINDOW`.
