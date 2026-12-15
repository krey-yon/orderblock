# TODO

Reviewed **15 December 2026 (UTC)** against the tree, tests, and live production checks. Completed items are kept below for traceability.

## Completed in this sweep

- [x] **Market / venue scope:** verified `TRADING_PROGRAMS` has 30 unique program addresses across 17 brands and matches all 30 addresses in [docs/solana-dex-coverage.md](docs/solana-dex-coverage.md); all 21 CoinGecko rows are represented. No brand is missing; remaining gaps are variant/route level.
- [x] **Orca / Raydium unknown recording:** unrecognized instructions on registered Orca and Raydium programs now emit `UnknownVariantRecord` entries with discriminator hex, raw bytes, and instruction path; covered by `orca_tests` and `raydium_tests`.
- [x] **Orca / Raydium known non-swap lists:** added verified `is_known_non_swap` lists for Whirlpool and Raydium families so deposits, withdrawals, and admin instructions do not flood unknown recording. Variant gaps for unverified families remain covered by unknown telemetry.
- [x] **Meteora balance fallback:** retained child SPL transfer fallback and added invocation-scoped pre/post token balance delta fallback for missing or zero-amount CPI events, guarded against double counting primary decoded swaps; covered by `fallback_decoder_tests`.
- [x] **DAMM v1 Token-2022 fees:** corrected `TransferCheckedWithFee` parsing, tracks withheld fees for net amounts, and overrides exact source/destination deltas from pre/post token balances; covered by `decoder_tests`.
- [x] **Slot lifecycle telemetry:** `/health` metrics now expose `slotsFetched`, `slotsRetried`, and `slotsAbandoned` alongside existing queue/gap counters.
- [x] **Per-venue capture telemetry:** `/health` metrics expose bounded `venueDecoderCapture` entries with `decodedSwaps`, `unknownVariants`, and `decodedVsUnknownRatio` (decoded swaps divided by decoded swaps plus unknown-variant observations). Raw `getBlock` data has no ground-truth public swap label, so this is an internal decoder-observability ratio, not an external volume-capture ratio.
- [x] **Deterministic replay mode:** `/?fixture=1` renders a complete offline fixture with window, ranking, and market transforms, token detail, inspector, and tape with no backend or WebSocket dependency, while keeping the `FIXTURE PREVIEW — NOT LIVE MAINNET DATA` banner. Covered by `scripts/check-replay.mjs`.
- [x] **Trade tape virtualization:** `TradeTapeDrawer` now renders filtered rows through `@tanstack/react-virtual` inside the existing scroll container while preserving scroll-hold/follow behavior and the 400-row cap.
- [x] **RPC budget check:** live sample showed about 14,632 of 250,000 daily requests used (5.9%); no Helius plan upgrade is needed. Raising RPC caps is not justified while provider throttles/cooldowns are observed; monitor during the soak before changing limits.
- [x] **Backfill gating check:** the 2 s pause when `queue_age_ms > 5000` is working as intended during backfill bursts; leave thresholds unchanged until contiguous coverage is complete and soaked.
- [x] **Snapshot caps review:** keep 40 rows / 40 tape items for now. Warm payloads were 286–343 KB with a prior median total latency of 2.46 s, and later snapshots under heavy backfill were slower; raising payload caps would add pressure. The tape drawer is virtualized so a future cap increase can be evaluated independently.
- [x] **Mint exclusion re-check:** mature live snapshots excluded 52.6–53.2% of observed non-quote mints under the default `MIN_LIQUIDITY_USD=5000` / `MIN_SWAPS_WINDOW=2` floors (sample range 49–62%). Excluded tokens stay visible in rows/searchUniverse and are documented in [docs/signals.md](docs/signals.md); thresholds remain unchanged.

## Open follow-ups and operator items

- [ ] Expand variant-level decoder coverage using `venueDecoderCapture` unknown-variant telemetry and add replay fixtures as new variants appear; extend Orca Wavebreak / Raydium LaunchLab / Raydium Stable non-swap lists from upstream IDLs.
- [ ] Add an independent ground-truth comparison against a public swap index for an external capture-ratio check beyond the internal `decodedVsUnknownRatio`.
- [ ] Monitor provider throttle/cooldown behavior and daily budget during a sustained soak; adjust backoff/rate caps or upgrade the Helius plan only when measured usage justifies it.
- [ ] Complete the full 6.5 h contiguous coverage window and a 30–60 minute steady-state soak; document the results in [docs/benchmarks.md](docs/benchmarks.md).
- [ ] Record the 2–3 minute demo video from [docs/demo-script.md](docs/demo-script.md) (operator).
- [ ] Confirm hackathon eligibility/rules and license expectations, and add a root `LICENSE` if required (operator).
- [ ] Smoke-test `docker compose up --build` on a Docker host (not available on this workstation) and run a manual mobile device pass.
