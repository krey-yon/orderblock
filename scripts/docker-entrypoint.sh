#!/usr/bin/env bash
set -euo pipefail

BACKEND_PORT="${BACKEND_PORT:-${PORT:-8080}}"
FRONTEND_PORT="${FRONTEND_PORT:-3000}"
DATABASE_URL="${DATABASE_URL:-sqlite:///app/data/orderblock.db?mode=rwc}"

mkdir -p /app/data

cleanup() {
  echo "Shutting down OrderBlock full-stack container..."
  kill "${BACKEND_PID:-}" "${FRONTEND_PID:-}" 2>/dev/null || true
  wait "${BACKEND_PID:-}" "${FRONTEND_PID:-}" 2>/dev/null || true
}

trap cleanup INT TERM EXIT

echo "Starting Next.js frontend on 0.0.0.0:${FRONTEND_PORT} (backend upstream http://127.0.0.1:${BACKEND_PORT})..."
(
  cd /app
  export BACKEND_INTERNAL_URL="http://127.0.0.1:${BACKEND_PORT}"
  exec ./node_modules/.bin/next start -H 0.0.0.0 -p "${FRONTEND_PORT}"
) &
FRONTEND_PID=$!

echo "Starting orderblock-backend on ${HOST:-0.0.0.0}:${BACKEND_PORT} (UI upstream http://127.0.0.1:${FRONTEND_PORT})..."
(
  cd /app/backend
  export HOST="${HOST:-0.0.0.0}"
  export PORT="${BACKEND_PORT}"
  export FRONTEND_UPSTREAM="http://127.0.0.1:${FRONTEND_PORT}"
  export DATABASE_URL="${DATABASE_URL}"
  exec /usr/local/bin/orderblock-backend
) &
BACKEND_PID=$!

wait -n "$FRONTEND_PID" "$BACKEND_PID"
EXIT_CODE=$?
echo "Process exited with status ${EXIT_CODE}; terminating container."
exit "$EXIT_CODE"
