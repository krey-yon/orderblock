# Signals, windows, and data limitations

OrderBlock is a read-only market-flow terminal. It does not connect a wallet, hold funds, or execute trades. Every metric below is computed from finalized Solana blocks decoded by the local backend or from provider metadata supplied by CoinGecko.

## Rolling windows

`5m`, `15m`, `1h`, and `6h` are trailing windows ending at the snapshot watermark (`asOf`, the block time of the latest covered finalized block). Sparkline and card candle buckets are `15s`, `60s`, `180s`, and `900s` respectively.

Each swap is attributed once per execution by `(cluster, signature, instruction_path, event_ordinal)`. Duplicate events inside aggregator or CPI routes are collapsed to that key.

## Swap pricing

- Each decoded swap has a quote leg in USDC, USDT, or SOL when possible. `pricing/mod.rs` maps the quote leg to USD using CoinGecko quote history (`SOL/USDC/USDT` 24h series refreshed every 60s) with a `QUOTE_FRESHNESS_SECS` freshness limit (default 900s).
- `pricedFraction` is priced executions divided by total executions in the selected window and market. When CoinGecko credentials are missing or all quote observations are stale, `pricedFraction` is `0` and USD volume is `0`; the UI reports the condition rather than inventing values.
- `venueVolumeUsd` sums USD amounts of priced executions. `venueBuyShare` is quote-into-pool USD divided by all non-quote USD legs where exactly one leg is a quote asset.

## Per-token metrics (`snapshot.rs`)

- `buyUsd`, `sellUsd`, `volumeUsd`, `netFlowUsd`: priced quote-in (buy) and token-in (sell) legs; `volumeUsd = buyUsd + sellUsd`; `netFlowUsd = buyUsd - sellUsd`.
- `vwapUsd`: priced USD sum divided by priced token quantity across the token's window legs.
- `referencePool`: the highest-liquidity non-quarantined pool with window activity for the token (ties broken by window volume, then pubkey). Price observations are restricted to this pool.
- `priceUsd`: latest reference-pool observation within `BASELINE_FRESHNESS_SECS` (default 1800s).
- `baselinePriceUsd`: latest pre-window observation in the reference pool within the baseline freshness band before the window cutoff.
- `returnPct`: `100 * (priceUsd / baselinePriceUsd - 1)`. It is `null` when either observation is unavailable.
- `sparkline`: 20 equal buckets over the window filled from reference-pool price observations.
- `liquidityUsd`: sum of liquidity for non-quarantined pools active in the window, falling back to mint-level provider liquidity.
- `eligible`: non-quote mint, `liquidityUsd >= MIN_LIQUIDITY_USD` (default 5,000), and `swaps >= MIN_SWAPS_WINDOW` (default 2). Rankings place eligible tokens first.
- `breadth`: advancing, declining, and unchanged counts over eligible non-quote tokens using `returnPct` greater than `+0.0001`, less than `-0.0001`, or otherwise unchanged.
- Ranking modes: `gainers` (return descending), `losers` (return ascending), `most_traded` (volume), `top_sellers` (`sellUsd`).
- Flow flags (`microstructure.rs`): whale threshold is `max(5,000 USD, p95 swap USD)` for the window; arb, sweep, and sandwich flags inspect repeated signatures/pools and sign patterns inside the same block/window. They are heuristics and are labelled as such in the tape.

## Client-side signal ensemble (`src/lib/orderblock/signals.ts`)

Signals are computed in the browser from the selected snapshot's search universe (falling back to ranked rows) and update with the feed.

| Factor | Formula |
|---|---|
| `trend` | `2 * percentileRank(returnPct) - 1`; if return is null, `0.3 * sign(netFlowUsd)` |
| `volume` | percentile rank of positive `volumeUsd` |
| `risk` | percentile rank of non-null `liquidityUsd`; `0.25` when null |
| `timing` | `1 - min(1, abs(stretchZ) / 2)`; `stretchZ = (priceUsd - vwapUsd) / stdev(sparkline)`; `0.5` when unavailable |
| `contrarian` | `0.6` with no crowded side, `0.2` on the crowded side, `1.0` opposite it |
| `crowdedSide` | set only when `advancing + declining >= 8` and `abs((advancing - declining) / sample) >= 0.6` |
| `agreement` | `0.35*timing + 0.25*volume + 0.20*risk + 0.20*contrarian` |
| `ensemble` | `sign(trend) * agreement * (0.4 + 0.6 * abs(trend))`, in `[-1, 1]` |

Flags use window-relative ranks (`MOVE_HOT = 0.60`, `VOLUME_HOT = 0.60`, `VOLUME_COLD = 0.35`, `STRETCH_Z = 2`):

- `confirmed`: large absolute move with rising participation.
- `trap`: large absolute move on thin volume.
- `late`: token is on the crowded side of the tape.
- `stretched`: price is at least two sparkline standard deviations from VWAP.
- Display priority when space is limited: `trap > late > stretched > confirmed`.

These are descriptive flow heuristics, not investment advice or predictions.

## Coverage and data limitations

- **Partial decoder coverage.** The backend registers 30 program addresses across 17 venue brands on Solana. Coverage is scoped to recognized swap instruction/event shapes with invocation-scoped token movements; unsupported variants, other programs, and non-swap activity are not counted. See [solana-dex-coverage.md](solana-dex-coverage.md) for per-venue evidence and replay fixtures.
- **Different scopes.** The global market stats strip comes from CoinGecko provider aggregates; the terminal tiles, breadth, returns, and tape come from locally decoded finalized swaps. They answer different questions and should not be added together.
- **Ingestion completeness.** `completeness` is `synchronizing`, `partial`, or `current`. `GET /ready` returns HTTP 503 with machine-readable reasons until the configured coverage window is contiguous, no unresolved gaps remain, the latest block is fresh, and the WebSocket is connected. The UI shows partial/stale/offline states explicitly.
- **Liquidity exclusion.** Tokens below the liquidity or swap-count thresholds appear in rows/tape but are excluded from breadth, rankings priority, and signals unless they meet eligibility. Long-tail coverage is therefore intentionally narrower than raw swap decoding.
- **Quote availability.** Tokens with no fresh quote-leg price are shown as unpriced; their swaps contribute to `unpricedSwaps` and `pricedFraction` but not to USD volume, returns, or liquidity. CoinGecko outages or an exhausted plan lower `pricedFraction` visibly rather than silently.
- **Reference-pool pricing.** A token trading across many pools is priced from one reference pool. A pool with anomalous last price can be quarantined by the microstructure check and excluded from liquidity and reference selection.
- **Network and provider limits.** RPC and CoinGecko quotas bound backfill speed. The ingest pipeline prioritizes live finalized blocks, retries unresolved slots through the gap ledger, caps aggregate RPC rate, and pauses historical backfill at the optional daily budget while live ingest continues.
- **Read-only by construction.** There is no wallet connection, signing, order placement, or custody code in the terminal.
