# OrderBlock demo script (2–3 minutes)

Target: **https://orderblock-puce.vercel.app/**. Record at 1440×900, browser zoom 100%, dark theme. Have **https://api.specter.kreyon.in/ready** open in a second tab only for the operations beat.

## Pre-flight (before recording)

1. **Confirm the backend returns JSON, not a hosting error page.**
   ```bash
   curl -fsS https://api.specter.kreyon.in/health | jq '{ws: .ingest.wsConnected, coverage: .ingest.coverageStatus, backfill: .ingest.backfillComplete, swaps: .ingest.swapsRetained, ready: .readiness}'
   ```
   - If curl returns HTML instead of JSON (for example a Coolify 503 "Site not available" page), the backend is down or not routed; restore the Coolify deployment or use the local fallback below before recording.
   - Expected healthy shape: JSON with `ingest.wsConnected: true`. `readiness.ready: false` with `coverage_incomplete` in `reasons` (and `/ready` returning HTTP **503 JSON**) is normal after a cold start while the 6.5h backfill catches up. For recording you need live blocks and swaps growing, not `/ready` 200.

2. **Wait for snapshot rows and tape to warm up.**
   ```bash
   curl -fsS 'https://api.specter.kreyon.in/api/v1/snapshot?market=all&window=5m&ranking=gainers' \
     | jq '{rows: (.rows|length), cards: (.cards|length), tape: (.tape|length), swaps: .totalExecutions, pricedFraction, completeness, asOf, coverageStart, backfill: .telemetry.backfillComplete}'
   ```
   - Repeat until `rows`, `cards`, and `tape` are non-empty and `asOf` advances. A fresh backend needs live finalized blocks to arrive first; in the local 20s smoke test in `docs/benchmarks.md`, rows/tape reached 40/40 within ~20s. Treat that as a local smoke observation, not a production guarantee.
   - If `pricedFraction` is `0`, USD volume/returns render as `0`/`—` (pricing unavailable or stale) rather than invented values. Do not record that as a priced terminal unless you frame it as the explicit unpriced state.

3. **Know what is cached.** The backend serves a shared snapshot cache over REST + WebSocket deltas. The Vercel page server-side caches the snapshot for 2s and can fall back to a cached copy for up to 30s (markets 60s, fallback up to 10 min); the browser also polls REST every 3s while the WebSocket is down. Hard-refresh right before takes and confirm the dock UTC time advances.

4. **Browser setup.** Open `https://orderblock-puce.vercel.app/` (not `/admin`). The deployed frontend reaches REST via same-origin `/api/v1`, `/health`, `/ready` rewrites and WebSocket at `wss://api.specter.kreyon.in/ws`, so the backend host must be reachable from the recording browser. Confirm the dock reads `Feed CURRENT` or `Feed PARTIAL` (not `Feed SYNCING`/`OFFLINE`), defaults are `All Markets` + `Window 5m` + `Ranking Gain`, and the UTC clock in the dock/header advances. Reference screenshots live in `docs/screenshots/` (`terminal-desktop.png`, `token-inspector.png`, `trade-tape.png`, `terminal-mobile.png`, `admin-readiness.png`); re-capture if the live data looks stale.

## Shot list and voiceover

| Time | Screen | Action / what to say |
|---|---|---|
| 0:00–0:15 | Home terminal | Open `https://orderblock-puce.vercel.app/`. Point to the dock status chip (`Feed CURRENT` or `Feed PARTIAL`, as-of UTC time, `· N gaps` when present) and the header UTC time. "OrderBlock is a read-only Solana order-flow terminal. It decodes finalized swaps directly from 30 DEX program addresses across 17 venue brands, prices them in USD, and streams the result to one terminal. Decoder coverage is scoped by variant and route, not the whole market." |
| 0:15–0:40 | Dock controls | Market switching lives in the dock: click the market button (shows `All Markets`) to open its popover, then pick **Meteora → Orca → Raydium → PumpSwap → All Markets**. Reopen the dock market button for each brand; a market switch resets and resyncs the stage immediately. Then use the dock `Window` group **5m → 15m → 1h → 6h** and `Ranking` group **Gain → Loss → Vol → Sell** (titles: Top Gainers, Top Losers, Most Traded, Top Sellers). "Every view is a trailing window over the same decoded executions; the previous window's data stays visible while the new window resyncs." (If time is tight, click Meteora, Orca, PumpSwap only.) |
| 0:40–1:05 | Signal tiles + featured cards | Point to ranked mosaic tiles and featured cards. "Tiles show return, swaps, net flow on larger tiles, and on taller tiles with at least 10 swaps an ensemble score plus one flag: TRAP, CONF, LATE, or STRETCH. Featured cards show return, price, window swap count, Net flow, Vol / min, Liquidity, and Buy USD %. Returns and volume rate show a dash until a token has 10 swaps in the window. Flags are window-relative descriptive heuristics, not predictions." Formulas and thresholds are in `docs/signals.md`. |
| 1:05–1:35 | Token inspector | Click a tile or featured card to pin its inspector (`Token inspector: SYMBOL`); close with the X or `Esc`. Show the title row (symbol, name, category, short mint), price and return, the rolling-window strip (5m/15m/1h/6h cells with loading/empty/stale/unavailable states and `◐` partial markers), Buy/Sell, Net flow, Liquidity, VWAP, CVD ex-arb, OFI, Traders, Whale flow, Sweeps / MEV, Arb volume, then POOL CONTRIBUTIONS and LATEST SWAPS with Solscan links. "The inspector keeps every number tied to one selected window and shows how the other windows compare. Pricing uses the token's reference pool, and the note marks partial coverage and the 10-swap minimum for return and rate." |
| 1:35–2:00 | Trades panel + tape drawer | The `Trades` side panel is already visible at desktop width; the header `Trades` button toggles it. Open the full tape with dock `Tape` (or the header `Trade tape` strip). "The tape is a WebSocket stream of finalized swaps with USD size, venue, pool and Solscan transaction links. Rows carry WHALE, SWEEP, ARB, and MEV flags; these are heuristics, with MEV marking the sandwich heuristic." Point to the tape filters ALL / BUY / SELL, ALL FLOW / WHALE / SWEEP / MEV, HIDE ARB, the venue selector, and the UTC / DIR · PAIR / SIZE / USD / POOL / TX columns. Close with X. |
| 2:00–2:25 | Search + mobile width | Press `⌘K` (Ctrl+K on non-Mac) or click dock `⌘K` to open the Command Palette ("Jump to token, venue, timeframe, ranking, or /admin…"); type a symbol and press Enter to pin its inspector. Mention the header `Search tokens ⌘K` / dock `Find` token search popover as the alternate path. Resize below 768px (e.g., 390×844) and reload; click a card to open the mobile `Token Inspector` bottom sheet. "Desktop and mobile share the same snapshot store and explicit loading, empty, stale, and offline states." |
| 2:25–2:45 | `/admin` + `/ready` | Navigate to `/admin` (`OrderBlock Admin`). Show the header pills (`WS connected`/`WS down`, `ready` or `not ready (coverage_incomplete)`, `coverage <status>`), KPI cards (Indexed swaps / sec, Helius RPC failure rate, CoinGecko failure rate, Unresolved slot gaps, Retained swaps, RPC calls / sec), the `All DEX brands · 5m window` table, API providers, RPC pool keys, and Backend & storage state (backfill complete/running, unresolved gaps, SQLite size). Switch to the second tab `https://api.specter.kreyon.in/ready`: raw JSON, HTTP 200 only when current/gap-free/fresh/WS-connected, otherwise HTTP 503 with `reasons` such as `coverage_incomplete`. `/admin` itself reads `/health` + `/api/v1/admin/summary?window=5m`; the dock `Info` dialog is a quick in-terminal summary. "Data quality is public: priced share, coverage completeness, unresolved gaps, per-endpoint RPC throttles, and readiness reasons. When coverage or pricing is partial, the UI marks it `PARTIAL`, `◐`, or `CATCHING UP` instead of hiding it. `/ready` stays 503 `coverage_incomplete` until the 6.5h window is contiguous and gap-free, which is expected while backfill catches up." |
| 2:45–3:00 | README architecture / recap | Show the README architecture diagram or recap. "The backend is Rust, Axum, and SQLite WAL; the frontend is Next.js 16.5 and React 19.3. There is no wallet, custody, or execution. Decoder scope and limitations are in `docs/solana-dex-coverage.md` and `docs/signals.md`." If citing benchmarks, use the measured values in `docs/benchmarks.md` (local smoke plus the production sample); do not claim full 6.5h convergence unless `/ready` is actually 200. |

## Accurate talking points and things to avoid

- **30 program addresses / 17 venue brands**, but decoder coverage is partial by variant and route; failed transactions, deposits, withdrawals, and unsupported routes are excluded.
- **USD pricing** uses the quote leg (USDC/USDT/SOL) plus CoinGecko quote history. `pricedFraction` is priced executions over total executions in the window; pricing outages lower it visibly. Do not show unpriced swaps as USD values.
- **Windows** are trailing `5m`, `15m`, `1h`, `6h` ending at the snapshot `asOf` watermark. Return and volume rate require at least 10 swaps; rankings prioritize eligible tokens (liquidity ≥ $5,000 and ≥ 2 swaps by default; see `docs/signals.md`). Breadth counts eligible non-quote tokens only.
- **Signals** (TRAP, CONF, LATE, STRETCH and the ensemble score) are computed in the browser from the selected snapshot's search universe. They are descriptive flow heuristics, not advice or predictions.
- **Global market strip vs terminal:** the global stats strip comes from CoinGecko provider aggregates; tiles, breadth, returns, and tape come from locally decoded finalized swaps. Different scopes; do not add them together.
- **Readiness reasons** from `/ready`: `ingest_disabled`, `coverage_incomplete`, `no_covered_block`, `last_block_stale`, `pending_signatures`, `unresolved_slots`, `websocket_disconnected`. `coverage_incomplete` is expected after cold start until backfill is complete and coverage is current; live windows populate first, bounded by RPC and CoinGecko budgets.

## Capture checklist

- [x] Terminal desktop home, live data (`docs/screenshots/terminal-desktop.png`, 1440×900)
- [x] Token inspector pinned (`docs/screenshots/token-inspector.png`, 1440×900)
- [x] Trade tape drawer open (`docs/screenshots/trade-tape.png`, 1440×900)
- [x] Mobile width terminal (`docs/screenshots/terminal-mobile.png`, 390×844 @2x)
- [x] Admin readiness view (`docs/screenshots/admin-readiness.png`, 1440×900)
- [ ] 2–3 minute screen recording with the voiceover above
- [ ] Export at 1080p or 1440×900, H.264 MP4, and upload/link the final video

## If the live feed or backfill looks incomplete

- **Partial coverage / backfill still running:** keep recording and show the honest states instead of hiding them. Look for `Feed PARTIAL`, the `· N gaps` suffix in the dock, `◐` partial markers in the inspector and window strip, `Data Health: CATCHING UP` in dock `Info`, `/admin` showing `not ready (coverage_incomplete)` and `Backfill running`, and `/ready` 503 JSON. Stick to `5m`/`15m` windows where live data exists; do not present the `6h` window as complete until coverage is current.
- **Rows/tape empty or returns showing `—`:** wait for live blocks to populate (watch `swapsRetained` and `asOf` advance). A dash for return/rate can simply mean fewer than 10 swaps for that token or incomplete observed minutes, not fabricated data. If `pricedFraction` is 0, show the unpriced/partial state or wait for pricing.
- **Backend returns Coolify 503 HTML on `/health`, `/ready`, `/api/v1/*`, or the dock stays `SYNCING`/`OFFLINE`:** waiting will not fix it. Restore the Coolify backend or record against the local stack: configure `backend/.env` with valid provider credentials (`COINGECKO_API_KEY` and Helius/RPC keys), run `./start.sh` (or `pnpm build && START_MODE=prod ./start.sh`) and open `http://localhost:3000`. Expect a cold-start sync with partial coverage; live windows populate first and backfill can take hours. Label the capture as a **local demo** against the local backend, not the hosted production deployment.
- **Deterministic offline fixture preview.** `/?fixture=1` on the deployed or local frontend renders a complete client-side fixture (from `src/lib/orderblock/replay.ts`) with working window/ranking/market transforms, inspector, and tape and no backend or WebSocket dependency. It is useful for a visual demo or feed outage, but it is static preview data, not recorded or live mainnet flow; keep the `FIXTURE PREVIEW — NOT LIVE MAINNET DATA` banner visible and never cite its numbers as measured production telemetry.
