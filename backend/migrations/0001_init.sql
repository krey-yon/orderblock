-- Meteora DLMM Market Terminal durable schema (SQLite WAL)

CREATE TABLE IF NOT EXISTS pools (
    pool_pubkey TEXT PRIMARY KEY,
    token_x_mint TEXT NOT NULL,
    token_y_mint TEXT NOT NULL,
    reserve_x TEXT NOT NULL,
    reserve_y TEXT NOT NULL,
    bin_step INTEGER NOT NULL,
    active_id INTEGER NOT NULL,
    pair_type INTEGER NOT NULL,
    token_x_program_flag INTEGER NOT NULL DEFAULT 0,
    token_y_program_flag INTEGER NOT NULL DEFAULT 0,
    liquidity_usd REAL,
    source TEXT NOT NULL,
    updated_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_pools_mints ON pools (token_x_mint, token_y_mint);

CREATE TABLE IF NOT EXISTS mints (
    mint_pubkey TEXT PRIMARY KEY,
    decimals INTEGER NOT NULL,
    token_program TEXT NOT NULL,
    symbol TEXT,
    name TEXT,
    category TEXT,
    image_url TEXT,
    coingecko_id TEXT,
    spot_price_usd REAL,
    liquidity_usd REAL,
    market_cap_usd REAL,
    metadata_updated_at INTEGER
);

CREATE TABLE IF NOT EXISTS swaps (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    cluster TEXT NOT NULL,
    signature TEXT NOT NULL,
    instruction_path TEXT NOT NULL,
    event_ordinal INTEGER NOT NULL,
    slot INTEGER NOT NULL,
    tx_index INTEGER,
    block_time INTEGER NOT NULL,
    pool_pubkey TEXT NOT NULL,
    trader_wallet TEXT,
    variant TEXT NOT NULL,
    swap_for_y INTEGER NOT NULL,
    mint_in TEXT NOT NULL,
    mint_out TEXT NOT NULL,
    raw_amount_in TEXT NOT NULL,
    raw_amount_out TEXT NOT NULL,
    decimals_in INTEGER NOT NULL,
    decimals_out INTEGER NOT NULL,
    quote_mint TEXT,
    usd_amount REAL,
    quote_price_usd REAL,
    quote_source TEXT,
    quote_age_secs INTEGER,
    is_priced INTEGER NOT NULL DEFAULT 0,
    fee_raw TEXT NOT NULL,
    protocol_fee_raw TEXT NOT NULL,
    fee_bps TEXT NOT NULL,
    created_at INTEGER NOT NULL,
    UNIQUE (cluster, signature, instruction_path, event_ordinal)
);

CREATE INDEX IF NOT EXISTS idx_swaps_time ON swaps (block_time DESC, slot DESC, tx_index DESC, event_ordinal DESC);
CREATE INDEX IF NOT EXISTS idx_swaps_pool_time ON swaps (pool_pubkey, block_time DESC);
CREATE INDEX IF NOT EXISTS idx_swaps_mint_in_time ON swaps (mint_in, block_time DESC);
CREATE INDEX IF NOT EXISTS idx_swaps_mint_out_time ON swaps (mint_out, block_time DESC);

CREATE TABLE IF NOT EXISTS quote_history (
    mint_pubkey TEXT NOT NULL,
    ts_secs INTEGER NOT NULL,
    price_usd REAL NOT NULL,
    source TEXT NOT NULL,
    PRIMARY KEY (mint_pubkey, ts_secs, source)
);

CREATE INDEX IF NOT EXISTS idx_quote_history_mint_ts ON quote_history (mint_pubkey, ts_secs DESC);

CREATE TABLE IF NOT EXISTS ingest_checkpoints (
    id TEXT PRIMARY KEY,
    last_covered_slot INTEGER NOT NULL,
    last_covered_block_time INTEGER NOT NULL,
    last_covered_signature TEXT,
    coverage_start_time INTEGER NOT NULL,
    backfill_cursor_signature TEXT,
    backfill_complete INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS pending_signatures (
    signature TEXT PRIMARY KEY,
    slot INTEGER,
    block_time INTEGER,
    source TEXT NOT NULL,
    attempts INTEGER NOT NULL DEFAULT 0,
    next_retry_at INTEGER NOT NULL DEFAULT 0,
    last_error TEXT,
    created_at INTEGER NOT NULL
);

CREATE INDEX IF NOT EXISTS idx_pending_retry ON pending_signatures (next_retry_at ASC, created_at ASC);

CREATE TABLE IF NOT EXISTS unknown_variants (
    signature TEXT NOT NULL,
    instruction_path TEXT NOT NULL,
    discriminator_hex TEXT NOT NULL,
    slot INTEGER NOT NULL,
    block_time INTEGER,
    raw_b64 TEXT NOT NULL,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (signature, instruction_path)
);
