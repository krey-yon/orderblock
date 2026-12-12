# syntax=docker/dockerfile:1

FROM rust:1.90-slim AS builder
WORKDIR /app
RUN apt-get update \
    && apt-get install -y --no-install-recommends build-essential pkg-config \
    && rm -rf /var/lib/apt/lists/*
COPY Cargo.toml Cargo.lock ./
# Cache dependency compilation with a stub main.
RUN mkdir -p src && printf 'fn main(){}' > src/main.rs && cargo build --release && rm -rf src
COPY . .
RUN touch src/main.rs && cargo build --release

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/*
WORKDIR /app
COPY --from=builder /app/target/release/orderblock-backend /usr/local/bin/orderblock-backend
COPY --from=builder /app/migrations ./migrations
ENV HOST=0.0.0.0 \
    PORT=3000 \
    DATABASE_URL=sqlite://data/orderblock.db?mode=rwc
RUN mkdir -p /app/data
EXPOSE 3000
CMD ["orderblock-backend"]
