use crate::decoder::dlmm::{DecodedLbPair, UnknownVariantRecord};
use serde::{Deserialize, Serialize};
use sqlx::sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous};
use sqlx::{Row, SqlitePool};
use std::path::Path;
use std::str::FromStr;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PoolRow {
    pub pool_pubkey: String,
    pub venue: String,
    pub token_x_mint: String,
    pub token_y_mint: String,
    pub reserve_x: String,
    pub reserve_y: String,
    pub bin_step: i64,
    pub active_id: i64,
    pub pair_type: i64,
    pub token_x_program_flag: i64,
    pub token_y_program_flag: i64,
    pub liquidity_usd: Option<f64>,
    pub source: String,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MintRow {
    pub mint_pubkey: String,
    pub decimals: u8,
    pub token_program: String,
    pub symbol: Option<String>,
    pub name: Option<String>,
    pub category: Option<String>,
    pub image_url: Option<String>,
    pub coingecko_id: Option<String>,
    pub spot_price_usd: Option<f64>,
    pub liquidity_usd: Option<f64>,
    pub market_cap_usd: Option<f64>,
    pub metadata_updated_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SwapRow {
    pub cluster: String,
    pub signature: String,
    pub instruction_path: String,
    pub event_ordinal: i64,
    pub slot: i64,
    pub tx_index: Option<i64>,
    pub block_time: i64,
    pub pool_pubkey: String,
    pub venue: String,
    pub trader_wallet: Option<String>,
    pub variant: String,
    pub swap_for_y: bool,
    pub mint_in: String,
    pub mint_out: String,
    pub raw_amount_in: String,
    pub raw_amount_out: String,
    pub decimals_in: u8,
    pub decimals_out: u8,
    pub quote_mint: Option<String>,
    pub usd_amount: Option<f64>,
    pub quote_price_usd: Option<f64>,
    pub quote_source: Option<String>,
    pub quote_age_secs: Option<i64>,
    pub is_priced: bool,
    pub fee_raw: String,
    pub protocol_fee_raw: String,
    pub fee_bps: String,
    pub created_at: i64,
}

#[derive(Debug, Clone)]
pub struct IngestCheckpoint {
    pub id: String,
    pub last_covered_slot: i64,
    pub last_covered_block_time: i64,
    pub last_covered_signature: Option<String>,
    pub coverage_start_time: i64,
    pub backfill_cursor_signature: Option<String>,
    pub backfill_complete: bool,
    pub updated_at: i64,
}

#[derive(Debug, Clone)]
pub struct PendingSignatureRow {
    pub signature: String,
    pub slot: Option<i64>,
    pub block_time: Option<i64>,
    pub source: String,
    pub attempts: i64,
    pub next_retry_at: i64,
    pub last_error: Option<String>,
}

pub async fn init_db(database_url: &str) -> Result<SqlitePool, sqlx::Error> {
    if let Some(raw_path) = database_url.strip_prefix("sqlite://") {
        let path_part = raw_path.split('?').next().unwrap_or(raw_path);
        if path_part != ":memory:"
            && let Some(parent) = Path::new(path_part).parent()
            && !parent.as_os_str().is_empty()
        {
            let _ = std::fs::create_dir_all(parent);
        }
    }

    let options = SqliteConnectOptions::from_str(database_url)?
        .create_if_missing(true)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .busy_timeout(std::time::Duration::from_secs(10));

    let pool = SqlitePoolOptions::new()
        .max_connections(8)
        .connect_with(options)
        .await?;

    sqlx::query("PRAGMA temp_store = MEMORY;")
        .execute(&pool)
        .await?;
    sqlx::query("PRAGMA mmap_size = 268435456;")
        .execute(&pool)
        .await?;

    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_pool(
    pool: &SqlitePool,
    pool_pubkey: &str,
    venue: &str,
    decoded: &DecodedLbPair,
    liquidity_usd: Option<f64>,
    source: &str,
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO pools (
            pool_pubkey, venue, token_x_mint, token_y_mint, reserve_x, reserve_y,
            bin_step, active_id, pair_type, token_x_program_flag, token_y_program_flag,
            liquidity_usd, source, updated_at
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)
        ON CONFLICT(pool_pubkey) DO UPDATE SET
            venue = excluded.venue,
            active_id = excluded.active_id,
            liquidity_usd = COALESCE(excluded.liquidity_usd, pools.liquidity_usd),
            updated_at = excluded.updated_at
        "#,
    )
    .bind(pool_pubkey)
    .bind(venue)
    .bind(&decoded.token_x_mint)
    .bind(&decoded.token_y_mint)
    .bind(&decoded.reserve_x)
    .bind(&decoded.reserve_y)
    .bind(i64::from(decoded.bin_step))
    .bind(i64::from(decoded.active_id))
    .bind(i64::from(decoded.pair_type))
    .bind(i64::from(decoded.token_x_program_flag))
    .bind(i64::from(decoded.token_y_program_flag))
    .bind(liquidity_usd)
    .bind(source)
    .bind(now_secs)
    .execute(pool)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn upsert_catalog_pool(
    pool: &SqlitePool,
    pool_pubkey: &str,
    venue: &str,
    token_x_mint: &str,
    token_y_mint: &str,
    liquidity_usd: Option<f64>,
    source: &str,
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO pools (
            pool_pubkey, venue, token_x_mint, token_y_mint, reserve_x, reserve_y,
            bin_step, active_id, pair_type, token_x_program_flag, token_y_program_flag,
            liquidity_usd, source, updated_at
        )
        VALUES (?1, ?2, ?3, ?4, '', '', 0, 0, 0, 0, 0, ?5, ?6, ?7)
        ON CONFLICT(pool_pubkey) DO UPDATE SET
            venue = excluded.venue,
            liquidity_usd = COALESCE(excluded.liquidity_usd, pools.liquidity_usd),
            source = CASE WHEN pools.source = 'program_scan' THEN pools.source ELSE excluded.source END,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(pool_pubkey)
    .bind(venue)
    .bind(token_x_mint)
    .bind(token_y_mint)
    .bind(liquidity_usd)
    .bind(source)
    .bind(now_secs)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn upsert_pools_batch(
    pool: &SqlitePool,
    rows: &[(String, DecodedLbPair)],
    venue: &str,
    source: &str,
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for (pool_pubkey, decoded) in rows {
        sqlx::query(
            r#"
            INSERT INTO pools (
                pool_pubkey, venue, token_x_mint, token_y_mint, reserve_x, reserve_y,
                bin_step, active_id, pair_type, token_x_program_flag, token_y_program_flag,
                liquidity_usd, source, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL, ?12, ?13)
            ON CONFLICT(pool_pubkey) DO UPDATE SET
                venue = excluded.venue,
                active_id = excluded.active_id,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(pool_pubkey)
        .bind(venue)
        .bind(&decoded.token_x_mint)
        .bind(&decoded.token_y_mint)
        .bind(&decoded.reserve_x)
        .bind(&decoded.reserve_y)
        .bind(i64::from(decoded.bin_step))
        .bind(i64::from(decoded.active_id))
        .bind(i64::from(decoded.pair_type))
        .bind(i64::from(decoded.token_x_program_flag))
        .bind(i64::from(decoded.token_y_program_flag))
        .bind(source)
        .bind(now_secs)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn upsert_catalog_pools_batch(
    pool: &SqlitePool,
    rows: &[(String, String, String, String)],
    source: &str,
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for (pool_pubkey, venue, token_x_mint, token_y_mint) in rows {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO pools (
                pool_pubkey, venue, token_x_mint, token_y_mint, reserve_x, reserve_y,
                bin_step, active_id, pair_type, token_x_program_flag, token_y_program_flag,
                liquidity_usd, source, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, '', '', 0, 0, 0, 0, 0, NULL, ?5, ?6)
            "#,
        )
        .bind(pool_pubkey)
        .bind(venue)
        .bind(token_x_mint)
        .bind(token_y_mint)
        .bind(source)
        .bind(now_secs)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn upsert_decoded_pools_batch(
    pool: &SqlitePool,
    rows: &[(String, String, DecodedLbPair)],
    source: &str,
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for (pool_pubkey, venue, decoded) in rows {
        sqlx::query(
            r#"
            INSERT INTO pools (
                pool_pubkey, venue, token_x_mint, token_y_mint, reserve_x, reserve_y,
                bin_step, active_id, pair_type, token_x_program_flag, token_y_program_flag,
                liquidity_usd, source, updated_at
            )
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, NULL, ?12, ?13)
            ON CONFLICT(pool_pubkey) DO UPDATE SET
                venue = excluded.venue,
                token_x_mint = excluded.token_x_mint,
                token_y_mint = excluded.token_y_mint,
                reserve_x = excluded.reserve_x,
                reserve_y = excluded.reserve_y,
                bin_step = excluded.bin_step,
                active_id = excluded.active_id,
                pair_type = excluded.pair_type,
                token_x_program_flag = excluded.token_x_program_flag,
                token_y_program_flag = excluded.token_y_program_flag,
                source = CASE WHEN pools.source = 'program_scan' THEN pools.source ELSE excluded.source END,
                updated_at = excluded.updated_at
            "#,
        )
        .bind(pool_pubkey)
        .bind(venue)
        .bind(&decoded.token_x_mint)
        .bind(&decoded.token_y_mint)
        .bind(&decoded.reserve_x)
        .bind(&decoded.reserve_y)
        .bind(i64::from(decoded.bin_step))
        .bind(i64::from(decoded.active_id))
        .bind(i64::from(decoded.pair_type))
        .bind(i64::from(decoded.token_x_program_flag))
        .bind(i64::from(decoded.token_y_program_flag))
        .bind(source)
        .bind(now_secs)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn upsert_mint_decimals_batch(
    pool: &SqlitePool,
    rows: &[(String, u8, String)],
) -> Result<(), sqlx::Error> {
    if rows.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for (mint_pubkey, decimals, token_program) in rows {
        sqlx::query(
            r#"
            INSERT INTO mints (mint_pubkey, decimals, token_program)
            VALUES (?1, ?2, ?3)
            ON CONFLICT(mint_pubkey) DO UPDATE SET
                decimals = excluded.decimals,
                token_program = CASE
                    WHEN mints.token_program = 'unknown' THEN excluded.token_program
                    ELSE mints.token_program
                END
            "#,
        )
        .bind(mint_pubkey)
        .bind(i64::from(*decimals))
        .bind(token_program)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn upsert_mint_decimals(
    pool: &SqlitePool,
    mint_pubkey: &str,
    decimals: u8,
    token_program: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO mints (mint_pubkey, decimals, token_program)
        VALUES (?1, ?2, ?3)
        ON CONFLICT(mint_pubkey) DO UPDATE SET
            decimals = excluded.decimals,
            token_program = CASE
                WHEN mints.token_program = 'unknown' THEN excluded.token_program
                ELSE mints.token_program
            END
        "#,
    )
    .bind(mint_pubkey)
    .bind(i64::from(decimals))
    .bind(token_program)
    .execute(pool)
    .await?;
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub async fn update_mint_metadata(
    pool: &SqlitePool,
    mint_pubkey: &str,
    decimals: u8,
    symbol: Option<&str>,
    name: Option<&str>,
    category: Option<&str>,
    image_url: Option<&str>,
    coingecko_id: Option<&str>,
    spot_price_usd: Option<f64>,
    liquidity_usd: Option<f64>,
    market_cap_usd: Option<f64>,
    updated_at: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO mints (
            mint_pubkey, decimals, token_program, symbol, name, category, image_url,
            coingecko_id, spot_price_usd, liquidity_usd, market_cap_usd, metadata_updated_at
        )
        VALUES (?1, ?2, 'spl-token', ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)
        ON CONFLICT(mint_pubkey) DO UPDATE SET
            symbol = COALESCE(excluded.symbol, mints.symbol),
            name = COALESCE(excluded.name, mints.name),
            category = COALESCE(excluded.category, mints.category),
            image_url = COALESCE(excluded.image_url, mints.image_url),
            coingecko_id = COALESCE(excluded.coingecko_id, mints.coingecko_id),
            spot_price_usd = COALESCE(excluded.spot_price_usd, mints.spot_price_usd),
            liquidity_usd = COALESCE(excluded.liquidity_usd, mints.liquidity_usd),
            market_cap_usd = COALESCE(excluded.market_cap_usd, mints.market_cap_usd),
            metadata_updated_at = excluded.metadata_updated_at
        "#,
    )
    .bind(mint_pubkey)
    .bind(i64::from(decimals))
    .bind(symbol)
    .bind(name)
    .bind(category)
    .bind(image_url)
    .bind(coingecko_id)
    .bind(spot_price_usd)
    .bind(liquidity_usd)
    .bind(market_cap_usd)
    .bind(updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn insert_quote_points(
    pool: &SqlitePool,
    points: &[(String, i64, f64, String)],
) -> Result<(), sqlx::Error> {
    if points.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for (mint, ts_secs, price_usd, source) in points {
        sqlx::query(
            r#"
            INSERT INTO quote_history (mint_pubkey, ts_secs, price_usd, source)
            VALUES (?1, ?2, ?3, ?4)
            ON CONFLICT(mint_pubkey, ts_secs, source) DO UPDATE SET
                price_usd = excluded.price_usd
            "#,
        )
        .bind(mint)
        .bind(*ts_secs)
        .bind(*price_usd)
        .bind(source)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

async fn insert_swap_row(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    swap: &SwapRow,
) -> Result<bool, sqlx::Error> {
    let res = sqlx::query(
        r#"
        INSERT OR IGNORE INTO swaps (
            cluster, signature, instruction_path, event_ordinal,
            slot, tx_index, block_time, pool_pubkey, venue, trader_wallet,
            variant, swap_for_y, mint_in, mint_out,
            raw_amount_in, raw_amount_out, decimals_in, decimals_out,
            quote_mint, usd_amount, quote_price_usd, quote_source, quote_age_secs, is_priced,
            fee_raw, protocol_fee_raw, fee_bps, created_at
        )
        VALUES (
            ?1, ?2, ?3, ?4,
            ?5, ?6, ?7, ?8, ?9, ?10,
            ?11, ?12, ?13, ?14,
            ?15, ?16, ?17, ?18,
            ?19, ?20, ?21, ?22, ?23, ?24,
            ?25, ?26, ?27, ?28
        )
        "#,
    )
    .bind(&swap.cluster)
    .bind(&swap.signature)
    .bind(&swap.instruction_path)
    .bind(swap.event_ordinal)
    .bind(swap.slot)
    .bind(swap.tx_index)
    .bind(swap.block_time)
    .bind(&swap.pool_pubkey)
    .bind(&swap.venue)
    .bind(&swap.trader_wallet)
    .bind(&swap.variant)
    .bind(if swap.swap_for_y { 1_i64 } else { 0_i64 })
    .bind(&swap.mint_in)
    .bind(&swap.mint_out)
    .bind(&swap.raw_amount_in)
    .bind(&swap.raw_amount_out)
    .bind(i64::from(swap.decimals_in))
    .bind(i64::from(swap.decimals_out))
    .bind(&swap.quote_mint)
    .bind(swap.usd_amount)
    .bind(swap.quote_price_usd)
    .bind(&swap.quote_source)
    .bind(swap.quote_age_secs)
    .bind(if swap.is_priced { 1_i64 } else { 0_i64 })
    .bind(&swap.fee_raw)
    .bind(&swap.protocol_fee_raw)
    .bind(&swap.fee_bps)
    .bind(swap.created_at)
    .execute(&mut **tx)
    .await?;

    Ok(res.rows_affected() > 0)
}

async fn insert_unknown_variant_row(
    tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
    unk: &UnknownVariantRecord,
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT OR IGNORE INTO unknown_variants (
            signature, instruction_path, discriminator_hex, slot, block_time, raw_b64, seen_at
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
        "#,
    )
    .bind(&unk.signature)
    .bind(&unk.instruction_path)
    .bind(&unk.discriminator_hex)
    .bind(unk.slot as i64)
    .bind(unk.block_time)
    .bind(&unk.raw_b64)
    .bind(now_secs)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

/// Atomically insert newly decoded swaps (deduplicated by unique key) and remove the signature from pending_signatures.
/// Returns only the swaps that were newly inserted so in-memory aggregates are never double-counted.
pub async fn commit_tx_swaps(
    pool: &SqlitePool,
    swaps: &[SwapRow],
    unknown_variants: &[UnknownVariantRecord],
    resolved_signature: &str,
    now_secs: i64,
) -> Result<Vec<SwapRow>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let mut inserted = Vec::new();

    for swap in swaps {
        if insert_swap_row(&mut tx, swap).await? {
            inserted.push(swap.clone());
        }
    }

    for unk in unknown_variants {
        insert_unknown_variant_row(&mut tx, unk, now_secs).await?;
    }

    sqlx::query("DELETE FROM pending_signatures WHERE signature = ?1")
        .bind(resolved_signature)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    Ok(inserted)
}

#[derive(Debug, Clone, Copy, sqlx::FromRow)]
pub struct MarketBlock {
    pub slot: i64,
    pub parent_slot: i64,
    pub block_time: i64,
}

pub async fn load_market_blocks(
    pool: &SqlitePool,
    scope: &str,
    since: i64,
) -> Result<Vec<MarketBlock>, sqlx::Error> {
    sqlx::query_as("SELECT slot, parent_slot, block_time FROM market_blocks WHERE scope = ?1 AND block_time >= ?2 ORDER BY slot")
        .bind(scope)
        .bind(since)
        .fetch_all(pool)
        .await
}

/// Atomically commit all decoded swaps for a finalized slot block in one SQLite transaction.
pub async fn commit_block_swaps(
    pool: &SqlitePool,
    scope: &str,
    block: MarketBlock,
    complete: bool,
    swaps: &[SwapRow],
    unknown_variants: &[UnknownVariantRecord],
    now_secs: i64,
) -> Result<Vec<SwapRow>, sqlx::Error> {
    let mut tx = pool.begin().await?;
    let mut inserted = Vec::new();

    for swap in swaps {
        if insert_swap_row(&mut tx, swap).await? {
            inserted.push(swap.clone());
        }
    }

    for unk in unknown_variants {
        insert_unknown_variant_row(&mut tx, unk, now_secs).await?;
    }

    let mut resolved_gap = false;
    if complete {
        let gap_del = sqlx::query("DELETE FROM slot_gaps WHERE scope = ?1 AND slot = ?2")
            .bind(scope)
            .bind(block.slot)
            .execute(&mut *tx)
            .await?;
        resolved_gap = gap_del.rows_affected() > 0;
        sqlx::query("INSERT OR IGNORE INTO market_blocks (scope, slot, parent_slot, block_time) VALUES (?1, ?2, ?3, ?4)")
        .bind(scope)
        .bind(block.slot)
        .bind(block.parent_slot)
        .bind(block.block_time)
        .execute(&mut *tx)
        .await?;
    }
    sqlx::query("DELETE FROM pending_signatures WHERE slot = ?1")
        .bind(block.slot)
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    if resolved_gap {
        crate::ingest::metrics::inc_gap_resolved();
    }
    Ok(inserted)
}

pub async fn enqueue_pending_signatures(
    pool: &SqlitePool,
    items: &[(&str, Option<i64>, Option<i64>, &str)],
    now_secs: i64,
) -> Result<(), sqlx::Error> {
    if items.is_empty() {
        return Ok(());
    }
    let mut tx = pool.begin().await?;
    for (sig, slot, block_time, source) in items {
        sqlx::query(
            r#"
            INSERT OR IGNORE INTO pending_signatures (
                signature, slot, block_time, source, attempts, next_retry_at, created_at
            )
            VALUES (?1, ?2, ?3, ?4, 0, ?5, ?5)
            "#,
        )
        .bind(sig)
        .bind(slot)
        .bind(block_time)
        .bind(source)
        .bind(now_secs)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

pub async fn mark_pending_retry(
    pool: &SqlitePool,
    signature: &str,
    attempts: i64,
    next_retry_at: i64,
    last_error: &str,
) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        UPDATE pending_signatures
        SET attempts = ?2, next_retry_at = ?3, last_error = ?4
        WHERE signature = ?1
        "#,
    )
    .bind(signature)
    .bind(attempts)
    .bind(next_retry_at)
    .bind(last_error)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn load_due_pending_signatures(
    pool: &SqlitePool,
    now_secs: i64,
    limit: i64,
) -> Result<Vec<PendingSignatureRow>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT signature, slot, block_time, source, attempts, next_retry_at, last_error
        FROM pending_signatures
        WHERE next_retry_at <= ?1
        ORDER BY created_at ASC
        LIMIT ?2
        "#,
    )
    .bind(now_secs)
    .bind(limit)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| PendingSignatureRow {
            signature: r.get("signature"),
            slot: r.get("slot"),
            block_time: r.get("block_time"),
            source: r.get("source"),
            attempts: r.get("attempts"),
            next_retry_at: r.get("next_retry_at"),
            last_error: r.get("last_error"),
        })
        .collect())
}

pub async fn count_pending_signatures(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    let row = sqlx::query("SELECT COUNT(*) as cnt FROM pending_signatures")
        .fetch_one(pool)
        .await?;
    Ok(row.get("cnt"))
}

pub async fn count_unknown_variants(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
    let row = sqlx::query("SELECT COUNT(*) as cnt FROM unknown_variants")
        .fetch_one(pool)
        .await?;
    Ok(row.get("cnt"))
}

pub async fn load_checkpoint(
    pool: &SqlitePool,
    cluster: &str,
) -> Result<Option<IngestCheckpoint>, sqlx::Error> {
    let row = sqlx::query(
        r#"
        SELECT id, last_covered_slot, last_covered_block_time, last_covered_signature,
               coverage_start_time, backfill_cursor_signature, backfill_complete, updated_at
        FROM ingest_checkpoints
        WHERE id = ?1
        "#,
    )
    .bind(cluster)
    .fetch_optional(pool)
    .await?;

    Ok(row.map(|r| IngestCheckpoint {
        id: r.get("id"),
        last_covered_slot: r.get("last_covered_slot"),
        last_covered_block_time: r.get("last_covered_block_time"),
        last_covered_signature: r.get("last_covered_signature"),
        coverage_start_time: r.get("coverage_start_time"),
        backfill_cursor_signature: r.get("backfill_cursor_signature"),
        backfill_complete: r.get::<i64, _>("backfill_complete") != 0,
        updated_at: r.get("updated_at"),
    }))
}

pub async fn save_checkpoint(pool: &SqlitePool, cp: &IngestCheckpoint) -> Result<(), sqlx::Error> {
    sqlx::query(
        r#"
        INSERT INTO ingest_checkpoints (
            id, last_covered_slot, last_covered_block_time, last_covered_signature,
            coverage_start_time, backfill_cursor_signature, backfill_complete, updated_at
        )
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
        ON CONFLICT(id) DO UPDATE SET
            last_covered_slot = excluded.last_covered_slot,
            last_covered_block_time = excluded.last_covered_block_time,
            last_covered_signature = COALESCE(excluded.last_covered_signature, ingest_checkpoints.last_covered_signature),
            coverage_start_time = excluded.coverage_start_time,
            backfill_cursor_signature = COALESCE(excluded.backfill_cursor_signature, ingest_checkpoints.backfill_cursor_signature),
            backfill_complete = excluded.backfill_complete,
            updated_at = excluded.updated_at
        "#,
    )
    .bind(&cp.id)
    .bind(cp.last_covered_slot)
    .bind(cp.last_covered_block_time)
    .bind(&cp.last_covered_signature)
    .bind(cp.coverage_start_time)
    .bind(&cp.backfill_cursor_signature)
    .bind(if cp.backfill_complete { 1_i64 } else { 0_i64 })
    .bind(cp.updated_at)
    .execute(pool)
    .await?;
    Ok(())
}

pub async fn load_all_pools(pool: &SqlitePool) -> Result<Vec<PoolRow>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT pool_pubkey, venue, token_x_mint, token_y_mint, reserve_x, reserve_y,
               bin_step, active_id, pair_type, token_x_program_flag, token_y_program_flag,
               liquidity_usd, source, updated_at
        FROM pools
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| PoolRow {
            pool_pubkey: r.get("pool_pubkey"),
            venue: r.get("venue"),
            token_x_mint: r.get("token_x_mint"),
            token_y_mint: r.get("token_y_mint"),
            reserve_x: r.get("reserve_x"),
            reserve_y: r.get("reserve_y"),
            bin_step: r.get("bin_step"),
            active_id: r.get("active_id"),
            pair_type: r.get("pair_type"),
            token_x_program_flag: r.get("token_x_program_flag"),
            token_y_program_flag: r.get("token_y_program_flag"),
            liquidity_usd: r.get("liquidity_usd"),
            source: r.get("source"),
            updated_at: r.get("updated_at"),
        })
        .collect())
}

pub async fn load_all_mints(pool: &SqlitePool) -> Result<Vec<MintRow>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT mint_pubkey, decimals, token_program, symbol, name, category,
               image_url, coingecko_id, spot_price_usd, liquidity_usd, market_cap_usd, metadata_updated_at
        FROM mints
        "#,
    )
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| MintRow {
            mint_pubkey: r.get("mint_pubkey"),
            decimals: r.get::<i64, _>("decimals").clamp(0, 18) as u8,
            token_program: r.get("token_program"),
            symbol: r.get("symbol"),
            name: r.get("name"),
            category: r.get("category"),
            image_url: r.get("image_url"),
            coingecko_id: r.get("coingecko_id"),
            spot_price_usd: r.get("spot_price_usd"),
            liquidity_usd: r.get("liquidity_usd"),
            market_cap_usd: r.get("market_cap_usd"),
            metadata_updated_at: r.get("metadata_updated_at"),
        })
        .collect())
}

pub async fn load_swaps_since(
    pool: &SqlitePool,
    min_block_time: i64,
) -> Result<Vec<SwapRow>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT cluster, signature, instruction_path, event_ordinal,
               slot, tx_index, block_time, pool_pubkey, venue, trader_wallet,
               variant, swap_for_y, mint_in, mint_out,
               raw_amount_in, raw_amount_out, decimals_in, decimals_out,
               quote_mint, usd_amount, quote_price_usd, quote_source, quote_age_secs, is_priced,
               fee_raw, protocol_fee_raw, fee_bps, created_at
        FROM swaps
        WHERE block_time >= ?1
        ORDER BY block_time ASC, slot ASC, COALESCE(tx_index, 0) ASC, id ASC
        "#,
    )
    .bind(min_block_time)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| SwapRow {
            cluster: r.get("cluster"),
            signature: r.get("signature"),
            instruction_path: r.get("instruction_path"),
            event_ordinal: r.get("event_ordinal"),
            slot: r.get("slot"),
            tx_index: r.get("tx_index"),
            block_time: r.get("block_time"),
            pool_pubkey: r.get("pool_pubkey"),
            venue: r.get("venue"),
            trader_wallet: r.get("trader_wallet"),
            variant: r.get("variant"),
            swap_for_y: r.get::<i64, _>("swap_for_y") != 0,
            mint_in: r.get("mint_in"),
            mint_out: r.get("mint_out"),
            raw_amount_in: r.get("raw_amount_in"),
            raw_amount_out: r.get("raw_amount_out"),
            decimals_in: r.get::<i64, _>("decimals_in").clamp(0, 18) as u8,
            decimals_out: r.get::<i64, _>("decimals_out").clamp(0, 18) as u8,
            quote_mint: r.get("quote_mint"),
            usd_amount: r.get("usd_amount"),
            quote_price_usd: r.get("quote_price_usd"),
            quote_source: r.get("quote_source"),
            quote_age_secs: r.get("quote_age_secs"),
            is_priced: r.get::<i64, _>("is_priced") != 0,
            fee_raw: r.get("fee_raw"),
            protocol_fee_raw: r.get("protocol_fee_raw"),
            fee_bps: r.get("fee_bps"),
            created_at: r.get("created_at"),
        })
        .collect())
}

pub async fn load_quote_history_since(
    pool: &SqlitePool,
    min_ts_secs: i64,
) -> Result<Vec<(String, i64, f64, String)>, sqlx::Error> {
    let rows = sqlx::query(
        r#"
        SELECT mint_pubkey, ts_secs, price_usd, source
        FROM quote_history
        WHERE ts_secs >= ?1
        ORDER BY ts_secs ASC
        "#,
    )
    .bind(min_ts_secs)
    .fetch_all(pool)
    .await?;

    Ok(rows
        .into_iter()
        .map(|r| {
            (
                r.get("mint_pubkey"),
                r.get("ts_secs"),
                r.get("price_usd"),
                r.get("source"),
            )
        })
        .collect())
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PruneStats {
    pub swaps_deleted: u64,
    pub quotes_deleted: u64,
    pub unknown_variants_deleted: u64,
    pub market_blocks_deleted: u64,
    pub slot_gaps_deleted: u64,
}

impl PruneStats {
    pub fn total_deleted(self) -> u64 {
        self.swaps_deleted
            + self.quotes_deleted
            + self.unknown_variants_deleted
            + self.market_blocks_deleted
            + self.slot_gaps_deleted
    }
}

/// Prune expired historical records in bounded batches so SQLite write locks stay brief.
pub async fn prune_old_records(
    pool: &SqlitePool,
    retain_since: i64,
    scope: &str,
    min_slot: u64,
    max_batch: i64,
) -> Result<PruneStats, sqlx::Error> {
    let limit = max_batch.max(1);

    let swaps_deleted = sqlx::query(
        "DELETE FROM swaps WHERE id IN (SELECT id FROM swaps WHERE block_time < ?1 LIMIT ?2)",
    )
    .bind(retain_since)
    .bind(limit)
    .execute(pool)
    .await?
    .rows_affected();

    let quotes_deleted = sqlx::query(
        "DELETE FROM quote_history WHERE rowid IN (SELECT rowid FROM quote_history WHERE ts_secs < ?1 LIMIT ?2)",
    )
    .bind(retain_since)
    .bind(limit)
    .execute(pool)
    .await?
    .rows_affected();

    let unknown_variants_deleted = sqlx::query(
        "DELETE FROM unknown_variants WHERE rowid IN (SELECT rowid FROM unknown_variants WHERE seen_at < ?1 LIMIT ?2)",
    )
    .bind(retain_since)
    .bind(limit)
    .execute(pool)
    .await?
    .rows_affected();

    let market_blocks_deleted = sqlx::query("DELETE FROM market_blocks WHERE block_time < ?1")
        .bind(retain_since)
        .execute(pool)
        .await?
        .rows_affected();

    let slot_gaps_deleted = sqlx::query("DELETE FROM slot_gaps WHERE scope = ?1 AND slot < ?2")
        .bind(scope)
        .bind(min_slot as i64)
        .execute(pool)
        .await?
        .rows_affected();

    Ok(PruneStats {
        swaps_deleted,
        quotes_deleted,
        unknown_variants_deleted,
        market_blocks_deleted,
        slot_gaps_deleted,
    })
}

/// Ask SQLite to checkpoint the WAL without blocking active readers/writers.
pub async fn checkpoint_wal(pool: &SqlitePool) {
    let _ = sqlx::query("PRAGMA wal_checkpoint(PASSIVE);")
        .execute(pool)
        .await;
}

/// Create a consistent online snapshot of the SQLite database using `VACUUM INTO`.
pub async fn backup_database(pool: &SqlitePool, dest_path: &Path) -> Result<(), sqlx::Error> {
    if let Some(parent) = dest_path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(sqlx::Error::Io)?;
    }
    if dest_path.exists() {
        std::fs::remove_file(dest_path).map_err(sqlx::Error::Io)?;
    }
    let path_str = dest_path.to_str().ok_or_else(|| {
        sqlx::Error::Configuration("backup destination path must be valid UTF-8".into())
    })?;
    sqlx::query("VACUUM INTO ?1")
        .bind(path_str)
        .execute(pool)
        .await?;
    Ok(())
}

/// Return total on-disk bytes for a file-backed SQLite database (main + WAL + SHM).
pub fn database_size_bytes(database_url: &str) -> Option<u64> {
    let raw_path = database_url.strip_prefix("sqlite://")?;
    let path_part = raw_path.split('?').next().unwrap_or(raw_path);
    if path_part.is_empty() || path_part == ":memory:" {
        return None;
    }
    let main_len = std::fs::metadata(path_part).ok()?.len();
    let wal_len = std::fs::metadata(format!("{path_part}-wal"))
        .map(|m| m.len())
        .unwrap_or(0);
    let shm_len = std::fs::metadata(format!("{path_part}-shm"))
        .map(|m| m.len())
        .unwrap_or(0);
    Some(main_len + wal_len + shm_len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ingest::gaps;

    fn sample_swap(sig: &str, slot: i64, block_time: i64) -> SwapRow {
        SwapRow {
            cluster: "mainnet-beta".to_string(),
            signature: sig.to_string(),
            instruction_path: "0".to_string(),
            event_ordinal: 0,
            slot,
            tx_index: Some(0),
            block_time,
            pool_pubkey: "pool1".to_string(),
            venue: "dlmm".to_string(),
            trader_wallet: Some("wallet1".to_string()),
            variant: "swap".to_string(),
            swap_for_y: true,
            mint_in: "mintA".to_string(),
            mint_out: "mintB".to_string(),
            raw_amount_in: "100".to_string(),
            raw_amount_out: "200".to_string(),
            decimals_in: 6,
            decimals_out: 6,
            quote_mint: Some("mintB".to_string()),
            usd_amount: Some(10.0),
            quote_price_usd: Some(1.0),
            quote_source: Some("spot".to_string()),
            quote_age_secs: Some(0),
            is_priced: true,
            fee_raw: "1".to_string(),
            protocol_fee_raw: "0".to_string(),
            fee_bps: "10".to_string(),
            created_at: block_time,
        }
    }

    #[tokio::test]
    async fn prune_old_records_removes_expired_swaps_quotes_and_gaps_in_batches() {
        let pool = init_db("sqlite::memory:").await.unwrap();
        let now = 1_700_000_000i64;

        let old_block = MarketBlock {
            slot: 90,
            parent_slot: 89,
            block_time: now - 10_000,
        };
        let fresh_block = MarketBlock {
            slot: 110,
            parent_slot: 109,
            block_time: now - 100,
        };
        commit_block_swaps(
            &pool,
            "scope",
            old_block,
            true,
            &[
                sample_swap("sig-old-1", 90, now - 10_000),
                sample_swap("sig-old-2", 90, now - 9_999),
            ],
            &[],
            now,
        )
        .await
        .unwrap();
        commit_block_swaps(
            &pool,
            "scope",
            fresh_block,
            true,
            &[sample_swap("sig-fresh", 110, now - 100)],
            &[],
            now,
        )
        .await
        .unwrap();

        sqlx::query("INSERT INTO quote_history (mint_pubkey, ts_secs, price_usd, source) VALUES ('SOL', ?1, 100.0, 'cg'), ('SOL', ?2, 105.0, 'cg')")
            .bind(now - 10_000)
            .bind(now - 100)
            .execute(&pool)
            .await
            .unwrap();
        gaps::record(&pool, "scope", 50).await.unwrap();
        gaps::record(&pool, "scope", 105).await.unwrap();

        let stats = prune_old_records(&pool, now - 1_000, "scope", 100, 10)
            .await
            .unwrap();
        assert_eq!(stats.swaps_deleted, 2);
        assert_eq!(stats.quotes_deleted, 1);
        assert_eq!(stats.market_blocks_deleted, 1);
        assert_eq!(stats.slot_gaps_deleted, 1);

        let remaining_swaps = load_swaps_since(&pool, 0).await.unwrap();
        assert_eq!(remaining_swaps.len(), 1);
        assert_eq!(remaining_swaps[0].signature, "sig-fresh");
        assert_eq!(gaps::count(&pool, "scope", 0).await.unwrap(), 1);
        pool.close().await;
    }

    #[tokio::test]
    async fn backup_database_and_restore_preserves_checkpoints_gaps_and_swaps() {
        let dir = std::env::temp_dir().join(format!(
            "orderblock_backup_test_{}_{}",
            std::process::id(),
            chrono::Utc::now().timestamp_nanos_opt().unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let src_path = dir.join("live.db");
        let backup_path = dir.join("backup.db");
        let src_url = format!("sqlite://{}?mode=rwc", src_path.display());

        let pool = init_db(&src_url).await.unwrap();
        let now = 1_700_000_000i64;
        let block = MarketBlock {
            slot: 200,
            parent_slot: 199,
            block_time: now,
        };
        commit_block_swaps(
            &pool,
            "mainnet-beta",
            block,
            true,
            &[sample_swap("sig-live-1", 200, now)],
            &[],
            now,
        )
        .await
        .unwrap();
        gaps::record(&pool, "mainnet-beta", 201).await.unwrap();
        save_checkpoint(
            &pool,
            &IngestCheckpoint {
                id: "mainnet-beta".to_string(),
                last_covered_slot: 200,
                last_covered_block_time: now,
                last_covered_signature: None,
                coverage_start_time: now - 300,
                backfill_cursor_signature: None,
                backfill_complete: false,
                updated_at: now,
            },
        )
        .await
        .unwrap();

        assert!(database_size_bytes(&src_url).is_some_and(|s| s > 0));
        backup_database(&pool, &backup_path).await.unwrap();
        pool.close().await;

        let backup_url = format!("sqlite://{}?mode=rw", backup_path.display());
        let restored = init_db(&backup_url).await.unwrap();
        assert_eq!(load_swaps_since(&restored, 0).await.unwrap().len(), 1);
        assert_eq!(gaps::count(&restored, "mainnet-beta", 0).await.unwrap(), 1);
        let cp = load_checkpoint(&restored, "mainnet-beta")
            .await
            .unwrap()
            .unwrap();
        assert_eq!(cp.last_covered_slot, 200);
        assert_eq!(cp.coverage_start_time, now - 300);
        restored.close().await;

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn batch_pool_and_mint_upserts_preserve_higher_priority_sources() {
        let pool = init_db("sqlite::memory:").await.unwrap();
        let now = 1_700_000_000i64;

        upsert_mint_decimals_batch(
            &pool,
            &[
                ("MintUnknown".to_string(), 6, "unknown".to_string()),
                ("MintSpl".to_string(), 9, "spl-token".to_string()),
            ],
        )
        .await
        .unwrap();
        upsert_mint_decimals_batch(
            &pool,
            &[("MintUnknown".to_string(), 6, "token-2022".to_string())],
        )
        .await
        .unwrap();

        let mints = load_all_mints(&pool).await.unwrap();
        let m_unk = mints
            .iter()
            .find(|m| m.mint_pubkey == "MintUnknown")
            .unwrap();
        assert_eq!(m_unk.token_program, "token-2022");
        assert_eq!(mints.len(), 2);

        // Seed swap_fallback pools, then verify upgrade -> on_demand and non-clobbering by swap_fallback.
        upsert_catalog_pools_batch(
            &pool,
            &[(
                "PoolUpgrade".to_string(),
                "dlmm".to_string(),
                "MintX".to_string(),
                "MintY".to_string(),
            )],
            "swap_fallback",
            now,
        )
        .await
        .unwrap();

        let decoded = DecodedLbPair {
            token_x_mint: "MintX".to_string(),
            token_y_mint: "MintY".to_string(),
            reserve_x: "ResX".to_string(),
            reserve_y: "ResY".to_string(),
            bin_step: 25,
            active_id: -42,
            pair_type: 1,
            token_x_program_flag: 0,
            token_y_program_flag: 1,
        };
        upsert_decoded_pools_batch(
            &pool,
            &[("PoolUpgrade".to_string(), "dlmm".to_string(), decoded)],
            "on_demand",
            now + 10,
        )
        .await
        .unwrap();

        // Trying to insert swap_fallback again must not overwrite on_demand reserves/bin_step/active_id.
        upsert_catalog_pools_batch(
            &pool,
            &[(
                "PoolUpgrade".to_string(),
                "dlmm".to_string(),
                "WrongX".to_string(),
                "WrongY".to_string(),
            )],
            "swap_fallback",
            now + 20,
        )
        .await
        .unwrap();

        let pools = load_all_pools(&pool).await.unwrap();
        let p = pools
            .iter()
            .find(|p| p.pool_pubkey == "PoolUpgrade")
            .unwrap();
        assert_eq!(p.source, "on_demand");
        assert_eq!(p.reserve_x, "ResX");
        assert_eq!(p.bin_step, 25);
        assert_eq!(p.active_id, -42);
        assert_eq!(p.token_x_mint, "MintX");

        pool.close().await;
    }
}
