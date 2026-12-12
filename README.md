# OrderBlock — Solana Mainnet Meteora DLMM Terminal

Real-time **Solana Mainnet · Meteora DLMM** market flow terminal combining a Rust Axum + SQLite (WAL) ingestion/analytics backend with a Next.js 16 + React 19 + TanStack visual terminal UI.

## One-Command Local Startup

1. Configure server-only credentials in `backend/.env` (copy from [backend/.env.example](backend/.env.example)):

```bash
cp backend/.env.example backend/.env
# Fill in COINGECKO_API_KEY, COINGECKO_PLAN (pro|demo), SOLANA_HTTP_URL, and SOLANA_WS_URL
```

2. Launch the unified terminal (Next.js frontend on `127.0.0.1:3001`, Rust Axum backend on `0.0.0.0:3000` serving `/ws`, `/health`, `/api/v1/snapshot`, and reverse-proxying the UI):

```bash
./start.sh
# or via pnpm:
pnpm dev:terminal
```

Production mode (after `pnpm build`):

```bash
START_MODE=prod ./start.sh
# or:
pnpm start:terminal
```

Open **http://localhost:3000**.

## Architecture & Key Paths

- **Backend**: [backend/src/main.rs](backend/src/main.rs) — Axum HTTP/WebSocket server, SQLite WAL persistence ([backend/migrations/0001_init.sql](backend/migrations/0001_init.sql)), Solana RPC/WS ingest ([backend/src/ingest/mod.rs](backend/src/ingest/mod.rs)), Meteora DLMM decoder ([backend/src/decoder/dlmm.rs](backend/src/decoder/dlmm.rs)), CoinGecko Pro/Demo pricing ([backend/src/pricing/mod.rs](backend/src/pricing/mod.rs)), UTC rolling window & breadth engine ([backend/src/analytics/mod.rs](backend/src/analytics/mod.rs)).
- **Frontend**: [src/app/page.tsx](src/app/page.tsx), [src/components/orderblock/terminal.tsx](src/components/orderblock/terminal.tsx), [src/components/orderblock/floating-dock.tsx](src/components/orderblock/floating-dock.tsx), [src/components/orderblock/trade-tape-drawer.tsx](src/components/orderblock/trade-tape-drawer.tsx), [src/lib/ws/meteora-socket.ts](src/lib/ws/meteora-socket.ts).
- **IDL & Decoder Provenance**:
  - Program ID: `LBUZKhRxPF3XUpBCjp4YzTKgLccjZhTSDM9YuVaPwxo`
  - Repo / Commit: `MeteoraAg/dlmm-sdk` @ `1532e540db41ac405dbf4c5bb2ddfceaa1f98ff1` (`lb_clmm` IDL `v0.12.0`)
