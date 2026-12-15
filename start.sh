#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
BACKEND_DIR="$ROOT_DIR/backend"
PORT="${PORT:-3000}"
FRONTEND_PORT="${FRONTEND_PORT:-3001}"
START_MODE="${START_MODE:-dev}"
# Keep Rust build artifacts out of the Next.js watched tree, or Turbopack
# never settles while cargo writes to them.
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/orderblock/target}"

if [ ! -f "$BACKEND_DIR/.env" ]; then
  echo "Missing $BACKEND_DIR/.env. Copy backend/.env.example to backend/.env and configure SOLANA_HTTP_URL, SOLANA_WS_URL, and COINGECKO_API_KEY." >&2
  exit 1
fi

mkdir -p "$BACKEND_DIR/data"

echo "Building orderblock-backend..."
if [ "$START_MODE" = "prod" ]; then
  cargo build --release --manifest-path "$BACKEND_DIR/Cargo.toml"
  BACKEND_BINARY="$CARGO_TARGET_DIR/release/orderblock-backend"
else
  cargo build --manifest-path "$BACKEND_DIR/Cargo.toml"
  BACKEND_BINARY="$CARGO_TARGET_DIR/debug/orderblock-backend"
fi

if [ "$START_MODE" = "prod" ]; then
  echo "Starting Next.js production frontend on 127.0.0.1:$FRONTEND_PORT..."
  (cd "$ROOT_DIR" && BACKEND_INTERNAL_URL="http://127.0.0.1:$PORT" ./node_modules/.bin/next start -H 127.0.0.1 -p "$FRONTEND_PORT") &
else
  echo "Starting Next.js dev frontend on 127.0.0.1:$FRONTEND_PORT..."
  (cd "$ROOT_DIR" && BACKEND_INTERNAL_URL="http://127.0.0.1:$PORT" ./node_modules/.bin/next dev -H 127.0.0.1 -p "$FRONTEND_PORT") &
fi
FRONTEND_PID=$!

echo "Starting orderblock-backend on 0.0.0.0:$PORT (proxying UI from 127.0.0.1:$FRONTEND_PORT)..."
(cd "$BACKEND_DIR" && PORT="$PORT" FRONTEND_UPSTREAM="http://127.0.0.1:$FRONTEND_PORT" BACKEND_INTERNAL_URL="http://127.0.0.1:$PORT" "$BACKEND_BINARY") &
BACKEND_PID=$!

cleanup() {
  echo ""
  echo "Shutting down OrderBlock Terminal..."
  kill "$BACKEND_PID" "$FRONTEND_PID" 2>/dev/null || true
  wait "$BACKEND_PID" "$FRONTEND_PID" 2>/dev/null || true
}

trap cleanup INT TERM EXIT

echo ""
echo "OrderBlock Meteora DLMM Terminal -> http://localhost:$PORT"
echo "Health endpoint                  -> http://localhost:$PORT/health"
echo "WebSocket stream                 -> ws://localhost:$PORT/ws"
echo ""

wait -n "$FRONTEND_PID" "$BACKEND_PID" 2>/dev/null || wait "$BACKEND_PID"
