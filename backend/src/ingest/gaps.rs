use sqlx::{Row, SqlitePool};
use std::time::{SystemTime, UNIX_EPOCH};

const MAX_DUE_SLOTS: i64 = 128;
const BASE_BACKOFF_SECS: i64 = 5;
const MAX_BACKOFF_SECS: i64 = 60 * 60;

/// Record a failed block fetch and schedule its next retry.
///
/// Attempts and schedule updates are performed in one SQLite upsert, so
/// concurrent ingest workers cannot overwrite each other's retry accounting.
pub async fn record(pool: &SqlitePool, scope: &str, slot: u64) -> Result<(), sqlx::Error> {
    let slot = slot as i64;
    let now = now_unix();
    sqlx::query(
        "INSERT INTO slot_gaps (scope, slot, attempts, next_retry_at, created_at, updated_at) \
         VALUES (?1, ?2, 1, ?3, ?4, ?4) \
         ON CONFLICT(scope, slot) DO UPDATE SET \
           attempts = slot_gaps.attempts + 1, \
           next_retry_at = excluded.created_at + MIN(?5 * (1 << MIN(slot_gaps.attempts, 10)), ?6), \
           updated_at = excluded.updated_at",
    )
    .bind(scope)
    .bind(slot)
    .bind(now + BASE_BACKOFF_SECS)
    .bind(now)
    .bind(BASE_BACKOFF_SECS)
    .bind(MAX_BACKOFF_SECS)
    .execute(pool)
    .await?;
    Ok(())
}

/// Persist queued slots in one transaction without disturbing existing retry leases.
pub async fn defer(pool: &SqlitePool, scope: &str, slots: &[u64]) -> Result<(), sqlx::Error> {
    if slots.is_empty() {
        return Ok(());
    }
    let now = now_unix();
    let mut query = sqlx::QueryBuilder::<sqlx::Sqlite>::new(
        "INSERT INTO slot_gaps (scope, slot, attempts, next_retry_at, created_at, updated_at) ",
    );
    query.push_values(slots, |mut row, slot| {
        row.push_bind(scope)
            .push_bind(*slot as i64)
            .push_bind(1)
            .push_bind(now + BASE_BACKOFF_SECS)
            .push_bind(now)
            .push_bind(now);
    });
    query.push(" ON CONFLICT(scope, slot) DO NOTHING");
    query.build().execute(pool).await?;
    Ok(())
}

/// Return a bounded batch of retryable slots, oldest scheduled first.
pub async fn due(pool: &SqlitePool, scope: &str, min_slot: u64) -> Result<Vec<u64>, sqlx::Error> {
    let rows = sqlx::query(
        "SELECT slot FROM slot_gaps \
         WHERE scope = ?1 AND slot >= ?2 AND next_retry_at <= ?3 \
         ORDER BY next_retry_at ASC, slot ASC LIMIT ?4",
    )
    .bind(scope)
    .bind(min_slot as i64)
    .bind(now_unix())
    .bind(MAX_DUE_SLOTS)
    .fetch_all(pool)
    .await?;

    rows.into_iter()
        .map(|row| {
            let slot: i64 = row.try_get("slot")?;
            Ok(slot as u64)
        })
        .collect()
}

/// Claim one due slot before enqueueing it. The temporary delay prevents a
/// second retry-loop pass (or another worker) from enqueueing the same slot.
/// A claim does not count as a failed fetch; `record` owns attempt accounting.
pub async fn claim(pool: &SqlitePool, scope: &str, slot: u64) -> Result<bool, sqlx::Error> {
    let now = now_unix();
    let result = sqlx::query(
        "UPDATE slot_gaps SET next_retry_at = ?1, updated_at = ?2 \
         WHERE scope = ?3 AND slot = ?4 AND next_retry_at <= ?2",
    )
    .bind(now + 120)
    .bind(now)
    .bind(scope)
    .bind(slot as i64)
    .execute(pool)
    .await?;
    Ok(result.rows_affected() == 1)
}

/// Count unresolved gaps at or above `min_slot` for one ingest scope.
pub async fn count(pool: &SqlitePool, scope: &str, min_slot: u64) -> Result<i64, sqlx::Error> {
    let row =
        sqlx::query("SELECT COUNT(*) AS count FROM slot_gaps WHERE scope = ?1 AND slot >= ?2")
            .bind(scope)
            .bind(min_slot as i64)
            .fetch_one(pool)
            .await?;
    row.try_get("count")
}

/// Return the age in seconds of the oldest unresolved gap at or above `min_slot`.
pub async fn oldest_age_secs(
    pool: &SqlitePool,
    scope: &str,
    min_slot: u64,
) -> Result<Option<u64>, sqlx::Error> {
    let row = sqlx::query(
        "SELECT MIN(created_at) AS oldest_created_at FROM slot_gaps WHERE scope = ?1 AND slot >= ?2",
    )
    .bind(scope)
    .bind(min_slot as i64)
    .fetch_one(pool)
    .await?;
    let oldest: Option<i64> = row.try_get("oldest_created_at")?;
    Ok(oldest.map(|ts| now_unix().saturating_sub(ts).max(0) as u64))
}

fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::init_db;

    async fn database() -> SqlitePool {
        init_db("sqlite::memory:").await.expect("test database")
    }

    #[tokio::test]
    async fn records_are_scoped_retryable_countable_and_resolvable() {
        let pool = database().await;

        record(&pool, "market-a", 100).await.unwrap();
        record(&pool, "market-a", 101).await.unwrap();
        record(&pool, "market-b", 100).await.unwrap();

        assert_eq!(count(&pool, "market-a", 0).await.unwrap(), 2);
        assert_eq!(count(&pool, "market-a", 101).await.unwrap(), 1);
        assert_eq!(count(&pool, "market-b", 0).await.unwrap(), 1);
        assert!(due(&pool, "market-a", 0).await.unwrap().is_empty());

        sqlx::query("UPDATE slot_gaps SET next_retry_at = 0 WHERE scope = 'market-a'")
            .execute(&pool)
            .await
            .unwrap();
        assert_eq!(due(&pool, "market-a", 101).await.unwrap(), vec![101]);

        let block = crate::db::MarketBlock {
            slot: 101,
            parent_slot: 100,
            block_time: 1,
        };
        for complete in [false, true, true] {
            crate::db::commit_block_swaps(&pool, "market-a", block, complete, &[], &[], 1)
                .await
                .unwrap();
            assert_eq!(
                crate::db::load_market_blocks(&pool, "market-a", 0)
                    .await
                    .unwrap()
                    .len(),
                usize::from(complete)
            );
            assert_eq!(
                count(&pool, "market-a", 0).await.unwrap(),
                if complete { 1 } else { 2 }
            );
        }
        assert_eq!(count(&pool, "market-a", 0).await.unwrap(), 1);
        assert_eq!(due(&pool, "market-a", 0).await.unwrap(), vec![100]);

        sqlx::query("UPDATE slot_gaps SET created_at = ?1 WHERE scope = 'market-a' AND slot = 100")
            .bind(now_unix() - 42)
            .execute(&pool)
            .await
            .unwrap();
        let age = oldest_age_secs(&pool, "market-a", 0)
            .await
            .unwrap()
            .unwrap();
        assert!(age >= 42);
        assert_eq!(oldest_age_secs(&pool, "market-a", 101).await.unwrap(), None);
        pool.close().await;
    }

    #[tokio::test]
    async fn repeated_failures_increment_attempts_and_apply_exponential_backoff() {
        let pool = database().await;
        record(&pool, "scope", 77).await.unwrap();
        record(&pool, "scope", 77).await.unwrap();

        let row = sqlx::query("SELECT attempts, created_at, next_retry_at FROM slot_gaps")
            .fetch_one(&pool)
            .await
            .unwrap();
        let attempts: i64 = row.get("attempts");
        let created_at: i64 = row.get("created_at");
        let next_retry_at: i64 = row.get("next_retry_at");
        assert_eq!(attempts, 2);
        assert!(next_retry_at >= created_at + 10);
        assert!(next_retry_at <= created_at + 11);
        pool.close().await;
    }

    #[tokio::test]
    async fn claim_is_atomic_and_does_not_count_as_an_attempt() {
        let pool = database().await;
        record(&pool, "scope", 77).await.unwrap();
        sqlx::query("UPDATE slot_gaps SET next_retry_at = 0")
            .execute(&pool)
            .await
            .unwrap();

        assert!(claim(&pool, "scope", 77).await.unwrap());
        assert!(!claim(&pool, "scope", 77).await.unwrap());
        let row = sqlx::query("SELECT attempts, next_retry_at FROM slot_gaps")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(row.get::<i64, _>("attempts"), 1);
        assert!(row.get::<i64, _>("next_retry_at") > now_unix());
        pool.close().await;
    }

    #[tokio::test]
    async fn deferral_keeps_all_slots_and_existing_leases() {
        let pool = database().await;
        defer(&pool, "scope", &[1, 2, 3]).await.unwrap();
        sqlx::query("UPDATE slot_gaps SET next_retry_at = 0")
            .execute(&pool)
            .await
            .unwrap();
        assert!(claim(&pool, "scope", 2).await.unwrap());
        defer(&pool, "scope", &[2, 3, 4]).await.unwrap();
        assert_eq!(count(&pool, "scope", 0).await.unwrap(), 4);
        assert_eq!(due(&pool, "scope", 0).await.unwrap(), vec![1, 3]);
        pool.close().await;
    }

    #[tokio::test]
    async fn due_batch_is_bounded() {
        let pool = database().await;
        for slot in 1..=MAX_DUE_SLOTS + 7 {
            record(&pool, "scope", slot as u64).await.unwrap();
        }
        sqlx::query("UPDATE slot_gaps SET next_retry_at = 0")
            .execute(&pool)
            .await
            .unwrap();

        let batch = due(&pool, "scope", 0).await.unwrap();
        assert_eq!(batch.len(), MAX_DUE_SLOTS as usize);
        assert_eq!(batch.first(), Some(&1));
        assert_eq!(batch.last(), Some(&(MAX_DUE_SLOTS as u64)));
        pool.close().await;
    }
}

#[cfg(test)]
mod recovery_tests {
    use super::*;
    use crate::config::AppConfig;
    use crate::db::{MarketBlock, commit_block_swaps, init_db, load_checkpoint, save_checkpoint};
    use crate::ingest::{coverage_window_secs, restore_coverage};

    #[tokio::test]
    async fn restart_checks_parent_chain_and_can_revoke_complete_checkpoint() {
        let db = init_db("sqlite::memory:").await.unwrap();
        let cfg = AppConfig::from_env();
        let now = chrono::Utc::now().timestamp();
        let start = now - coverage_window_secs(&cfg);
        for (slot, time) in [(101, start), (102, now)] {
            let block = MarketBlock {
                slot,
                parent_slot: slot - 1,
                block_time: time,
            };
            commit_block_swaps(&db, "a", block, true, &[], &[], now)
                .await
                .unwrap();
        }
        let restored = restore_coverage(&db, "a", &cfg, now)
            .await
            .unwrap()
            .unwrap();
        assert!(restored.backfill_complete);
        save_checkpoint(&db, &restored).await.unwrap();
        record(&db, "a", 103).await.unwrap();
        let partial = restore_coverage(&db, "a", &cfg, now)
            .await
            .unwrap()
            .unwrap();
        assert!(!partial.backfill_complete);
        let block = MarketBlock {
            slot: 104,
            parent_slot: 103,
            block_time: now,
        };
        commit_block_swaps(&db, "a", block, true, &[], &[], now)
            .await
            .unwrap();
        let partial = restore_coverage(&db, "a", &cfg, now)
            .await
            .unwrap()
            .unwrap();
        save_checkpoint(&db, &partial).await.unwrap();
        let saved = load_checkpoint(&db, "a").await.unwrap().unwrap();
        assert_eq!(saved.coverage_start_time, start);
        assert!(!saved.backfill_complete);
        let block = MarketBlock {
            slot: 103,
            parent_slot: 102,
            block_time: now,
        };
        commit_block_swaps(&db, "a", block, true, &[], &[], now)
            .await
            .unwrap();
        assert!(
            restore_coverage(&db, "a", &cfg, now)
                .await
                .unwrap()
                .unwrap()
                .backfill_complete
        );
    }
}
