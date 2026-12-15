# TODO

## Market / venue scope

- [ ] Add PumpSwap (`pAMMBay6oceH9fJKBRHGP5D4bD4sWpmSwMn52FMfXEA`), the largest missing venue.
- [ ] Add BisonFi (`BiSoNHVpsVZW2F7rx2eQ59yQwKxzU5NvBcmKshCSUypi`).
- [ ] Add the prop-AMM cluster: Tessera V (`TessVdML9pBGgG9yGks7o4HewRaXVAMuoVj4x83GLQH`), Manifest (`MNFSTqtC93rEfYHB6hF82sKdZpUDFWkViLByLd1k1Ms`), GoonFi V2 (`goonuddtQRrWqqn5nFyczVKaie28f3kDkHWkHtURSLE`), Scorch (`SCoRcH8c2dpjvcJD6FiPbCSQyQgu3PcUAWj2Xxx3mqn`), SolFi V2 (`SV2EYYJyRz2YhfXwXnhNAevDEui5Q6yrfyo13WtupPF`).
- [ ] Add the long tail: Phoenix (`PhoeNiXZ8ByJGLkxNfZRnkUfjvmuYqLR89jjFHGqdXY`), Lifinity, Saros, Aquifer, AlphaQ, ZeroFi, HumidiFi.
- [ ] Before each venue, confirm the program is still active and write a decoder with swap-only tests.

## RPC / ingest budget

- [ ] Upgrade the Helius plan when the current budget is no longer enough, then raise `RPC_MIN_INTERVAL_MS` from 280 (currently caps us at ~3.6 req/s) and `RPC_MAX_CONCURRENCY`.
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

- [ ] Virtualize the trade tape drawer before raising the 400-row cap further.
- [ ] Revisit the snapshot caps (40 rows, 40 tape items) once the feed is faster.
- [ ] Re-check the 55 % of mints excluded by `MIN_LIQUIDITY_USD` / `MIN_SWAPS_WINDOW`.
