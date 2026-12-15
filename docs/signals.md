# Signals, windows, and data limitations

OrderBlock is a read-only market-flow terminal. It does not connect a wallet, hold funds, or execute trades. Metrics below come from finalized Solana blocks decoded by the local backend, or from provider metadata (CoinGecko global stats, token metadata and quote history; venue pool catalogs such as the Orca API).

## Rolling windows

`5m`, `15m`, `1h`, and `6h` are trailing windows ending at the snapshot watermark (`asOf`, the latest covered finalized block time, or the latest retained swap time if later). Sparklines use 20 equal buckets over the selected window. Featured-card candles use `max(1, floor(window_secs / 24))`-second buckets aligned to epoch time and keep the last 24 candles. Token-detail OHLCV candles use `15s`, `60s`, `180s`, and `900s` for `5m`, `15m`, `1h`, and `6h` respectively.

Each swap is attributed once per execution by `(cluster, signature, instruction_path, event_ordinal)`. Duplicate events inside aggregator or CPI routes are collapsed to that key.

## Swap pricing

- Each decoded swap has a quote leg in USDC, USDT, or SOL when possible (quote priority USDC > USDT > SOL). `pricing/mod.rs` prices the quote leg using timestamped CoinGecko history (`SOL/USDC/USDT` 24h series refreshed every 60s): it takes the nearest observation at or before the swap's block time, else the nearest after it, within `QUOTE_FRESHNESS_SECS` (default 900s).
- `pricedFraction` is priced executions divided by total executions in the selected window and market (`1.0` when there are no executions). When CoinGecko credentials are missing, or no quote observation is fresh for a swap's block time, that swap is unpriced; with no priced swaps, USD volume is `0` and the UI shows the priced share rather than inventing values.
- `venueVolumeUsd` sums USD amounts of priced executions. `venueBuyShare` is USD of swaps whose input leg is a quote asset and output leg is not, divided by USD of all swaps where exactly one leg is a quote asset (`null` when that denominator is `0`).

## Per-token metrics (`snapshot.rs`)

- `buyUsd`, `sellUsd`, `volumeUsd`, `netFlowUsd`: priced USD of window swaps where the token is the output (`buyUsd`) or input (`sellUsd`) leg; every priced swap adds its USD amount to both its input and output mints, including non-quote pairs. `volumeUsd = buyUsd + sellUsd`; `netFlowUsd = buyUsd - sellUsd`.
- `vwapUsd`: priced USD sum divided by priced token quantity across the token's priced window legs.
- `referencePool`: highest-liquidity non-quarantined pool with priced window activity for the token (ties broken by priced window volume, then pubkey). Price observations are restricted to this pool.
- `priceUsd`: latest reference-pool observation within `BASELINE_FRESHNESS_SECS` (default 1800s) of `asOf`.
- `baselinePriceUsd`: latest pre-window observation in the reference pool within the baseline freshness band at or before the window cutoff.
- `returnPct`: `100 * (priceUsd / baselinePriceUsd - 1)`. It is `null` when either observation is unavailable.
- `sparkline`: 20 equal buckets over the window filled from reference-pool price observations.
- `liquidityUsd`: sum of liquidity for non-quarantined pools with priced window activity, falling back to mint-level provider liquidity when no active pool has a liquidity value.
- `eligible`: non-quote mint, `liquidityUsd >= MIN_LIQUIDITY_USD` (default 5,000), and `swaps >= MIN_SWAPS_WINDOW` (default 2). Rankings sort eligible tokens first, then non-quote mints ahead of quote mints.
- `breadth`: advancing, declining, and unchanged counts over eligible non-quote tokens with a non-null `returnPct` (`> +0.0001` advancing, `< -0.0001` declining, otherwise unchanged). Eligible tokens with a null `returnPct` are counted in `eligible` but in none of the three buckets.
- Ranking modes: `gainers` (return descending), `losers` (return ascending), `most_traded` (volume), `top_sellers` (`sellUsd`); null returns sort last.
- Flow flags (`microstructure.rs`): whale threshold is `max(5,000 USD, p95 priced swap USD)` when at least 20 priced swaps exist in the window, otherwise `5,000 USD` (p95 uses index `floor(0.95 * n)`). Arb marks swaps in a signature that both buys and sells the same non-quote mint with matched quantities (`|bought - sold| / max(bought, sold) <= 0.15`; falls back to all mints when the signature has only quote mints). Sweep marks non-arb swaps for the same mint on the same side across at least two pools in one signature. Sandwich flags a same-slot, same-pool bracket of at least three swaps where one non-empty trader wallet is front and back with reversed mints and at least one intervening same-direction swap from another wallet. They are heuristics, shown as `WHALE`, `SWEEP`, `ARB`, and `MEV` badges in the tape and as sweep/MEV counts and arb volume in the inspector.

## Client-side signal ensemble (`src/lib/orderblock/signals.ts`)

Signals are computed in the browser from the snapshot's `searchUniverse` (up to 210 rows), falling back to the top-40 `rows`, and update with the feed. Percentile ranks and flags are relative to whichever row set is present.

| Factor | Formula |
|---|---|
| `trend` | `2 * percentileRank(returnPct) - 1`; if return is null, `0.3 * sign(netFlowUsd)` |
| `volume` | percentile rank of positive `volumeUsd` |
| `risk` | percentile rank of non-null `liquidityUsd`; `0.25` when null |
| `timing` | `1 - min(1, abs(stretchZ) / 2)`; `stretchZ = (priceUsd - vwapUsd) / stdev(sparkline)` using population stdev over finite positive sparkline points; `stretchZ` is null and timing `0.5` unless price and positive VWAP exist, at least 2 valid sparkline points exist, and variance is positive |
| `contrarian` | `0.6` with no crowded side, `0.2` on the crowded side, `1.0` opposite it |
| `crowdedSide` | `bull` when `sample >= 8` and `skew >= 0.6`, `bear` when `sample >= 8` and `skew <= -0.6`, otherwise `null`, where `sample = advancing + declining` and `skew = (advancing - declining) / sample` (0 when `sample` is 0) |
| `agreement` | `0.35*timing + 0.25*volume + 0.20*risk + 0.20*contrarian` |
| `ensemble` | `sign(trend) * agreement * (0.4 + 0.6 * abs(trend))`, in `[-1, 1]` |

Flags use ranks over the same row sample (`MOVE_HOT = 0.60`, `VOLUME_HOT = 0.60`, `VOLUME_COLD = 0.35`, `STRETCH_Z = 2`); `moveRank` is the percentile rank of `abs(returnPct)` among non-null returns (`0` when `returnPct` is null):

- `confirmed`: `moveRank >= MOVE_HOT` and `volume >= VOLUME_HOT`.
- `trap`: `moveRank >= MOVE_HOT` and `volume <= VOLUME_COLD`.
- `late`: `crowdedSide !== null` and the token's `side` (sign of `returnPct`, or of `netFlowUsd` when `returnPct` is null) matches `crowdedSide`.
- `stretched`: `abs(stretchZ) >= STRETCH_Z`.
- Display priority when space is limited: `trap > late > stretched > confirmed`. Terminal tiles show at most one flag, only when `swaps >= 10`.

These are descriptive flow heuristics, not investment advice or predictions.

## Coverage and data limitations

- **Partial decoder coverage.** The backend registers 30 program addresses across 17 venue brands on Solana. Coverage is scoped to recognized swap instruction/event shapes with invocation-scoped token movements; unsupported variants, other programs, and non-swap activity are not counted. See [solana-dex-coverage.md](solana-dex-coverage.md) for per-venue evidence and replay fixtures.
- **Different scopes.** The global market stats strip comes from CoinGecko provider aggregates; the terminal tiles, breadth, returns, and tape come from locally decoded finalized swaps. They answer different questions and should not be added together.
- **Ingestion completeness.** `completeness` is `synchronizing`, `partial`, or `current`. `GET /ready` returns HTTP 503 with machine-readable reasons until ingest is enabled, coverage is `current` with backfill complete, a covered block exists and is at most 120s old, no pending signatures or unresolved slots remain, and the WebSocket is connected. The UI shows `SYNCING`, `PARTIAL`, `CURRENT`, `STALE`, and `OFFLINE` states explicitly.
- **Liquidity exclusion.** Tokens below the liquidity or swap-count thresholds remain in `rows` and `searchUniverse` and are still scored by signals, are ranked after eligible tokens, and are excluded from breadth counts. Long-tail coverage is therefore intentionally narrower than raw swap decoding.
- **Quote availability.** Tokens with no fresh quote-leg price show `—` for price and return; their swaps still count in `swaps` and `unpricedSwaps` and lower venue `pricedFraction`, but add nothing to USD volume, VWAP, price, return, or sparkline. Liquidity is provider/pool metadata, not derived from unpriced trade size. CoinGecko outages or an exhausted plan lower `pricedFraction` visibly rather than silently.
- **Reference-pool pricing.** A token trading across many pools is priced from one reference pool. A pool whose last price deviates by 3x or more from the cross-venue volume-weighted median can be quarantined (requires at least two priced pools with valid prices; if every pool is an outlier, none are quarantined) and is then excluded from liquidity and reference selection.
- **Decoder observability.** `/health` metrics expose `slotsFetched`, `slotsRetried`, and `slotsAbandoned` lifecycle counters, plus bounded per-venue `venueDecoderCapture` entries with `decodedSwaps`, `unknownVariants`, and `decodedVsUnknownRatio` (decoded swaps divided by decoded swaps plus unknown-variant observations). Unrecognized instructions on registered Orca, Raydium, and Meteora programs are recorded with their discriminator and instruction path, while known non-swap instructions are suppressed. The ratio measures decoder observability over observed activity, not capture against an independent public swap index.
- **Network and provider limits.** RPC and CoinGecko quotas bound backfill speed. The ingest pipeline prioritizes live finalized blocks, retries unresolved slots through the gap ledger, enforces per-endpoint limits plus an optional aggregate cap (`RPC_GLOBAL_MAX_RPS`), and pauses historical backfill at the optional daily budget while live ingest continues.
- **Read-only by construction.** There is no wallet connection, signing, order placement, or custody code in the terminal.
