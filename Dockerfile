# syntax=docker/dockerfile:1

FROM rust:1.92-slim AS backend-builder
WORKDIR /build
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential pkg-config \
    && rm -rf /var/lib/apt/lists/*
COPY backend/Cargo.toml backend/Cargo.lock ./
# Cache dependency compilation with a stub binary.
RUN mkdir -p src && printf 'fn main(){}' > src/main.rs && cargo build --release && rm -rf src
COPY backend/src ./src
COPY backend/migrations ./migrations
RUN touch src/main.rs && cargo build --release

FROM node:22-slim AS frontend-builder
WORKDIR /app
ENV NEXT_TELEMETRY_DISABLED=1
RUN corepack enable && corepack prepare pnpm@10.28.1 --activate
COPY package.json pnpm-lock.yaml pnpm-workspace.yaml ./
RUN pnpm install --frozen-lockfile
COPY src ./src
COPY public ./public
COPY next.config.ts tsconfig.json eslint.config.mjs ./
ARG BACKEND_INTERNAL_URL=http://127.0.0.1:3000
ENV BACKEND_INTERNAL_URL=${BACKEND_INTERNAL_URL}
RUN pnpm build

FROM node:22-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl wget tini \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=backend-builder /build/target/release/orderblock-backend /usr/local/bin/orderblock-backend
COPY --from=backend-builder /build/migrations /app/backend/migrations
COPY --from=frontend-builder /app/.next /app/.next
COPY --from=frontend-builder /app/node_modules /app/node_modules
COPY --from=frontend-builder /app/package.json /app/package.json
COPY --from=frontend-builder /app/next.config.ts /app/next.config.ts
COPY --from=frontend-builder /app/public /app/public
COPY scripts/docker-entrypoint.sh /usr/local/bin/docker-entrypoint.sh
RUN chmod +x /usr/local/bin/docker-entrypoint.sh \
    && mkdir -p /app/data /app/backend
ENV NODE_ENV=production \
    NEXT_TELEMETRY_DISABLED=1 \
    HOST=0.0.0.0 \
    PORT=3000 \
    BACKEND_PORT=3000 \
    FRONTEND_PORT=8080 \
    DATABASE_URL=sqlite:///app/data/orderblock.db?mode=rwc
VOLUME ["/app/data"]
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=5s --start-period=30s --retries=3 CMD curl -sf http://127.0.0.1:3000/health >/dev/null && curl -sf http://127.0.0.1:3000/ >/dev/null || exit 1
ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["/usr/local/bin/docker-entrypoint.sh"]
