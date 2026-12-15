use serde::Serialize;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

const STAGE_COUNT: usize = 6;
const QUEUE_COUNT: usize = 5;
const DURATION_BUCKETS_MS: [u64; 10] = [1, 5, 10, 25, 50, 100, 250, 500, 1_000, 5_000];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Stage {
    RpcFetch,
    Decode,
    DbWrite,
    AnalyticsApply,
    Enrich,
    EndToEnd,
}

impl Stage {
    const ALL: [Self; STAGE_COUNT] = [
        Self::RpcFetch,
        Self::Decode,
        Self::DbWrite,
        Self::AnalyticsApply,
        Self::Enrich,
        Self::EndToEnd,
    ];

    const fn index(self) -> usize {
        match self {
            Self::RpcFetch => 0,
            Self::Decode => 1,
            Self::DbWrite => 2,
            Self::AnalyticsApply => 3,
            Self::Enrich => 4,
            Self::EndToEnd => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Queue {
    PendingSignatures,
    LiveBlocks,
    BackfillBlocks,
    UnresolvedSlots,
    Metadata,
}

impl Queue {
    const ALL: [Self; QUEUE_COUNT] = [
        Self::PendingSignatures,
        Self::LiveBlocks,
        Self::BackfillBlocks,
        Self::UnresolvedSlots,
        Self::Metadata,
    ];

    const fn index(self) -> usize {
        match self {
            Self::PendingSignatures => 0,
            Self::LiveBlocks => 1,
            Self::BackfillBlocks => 2,
            Self::UnresolvedSlots => 3,
            Self::Metadata => 4,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DurationBucket {
    /// Inclusive upper bound in milliseconds; `None` is the overflow bucket.
    pub le_ms: Option<u64>,
    pub count: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StageDurationSnapshot {
    pub stage: Stage,
    pub count: u64,
    pub sum_micros: u64,
    pub buckets: Vec<DurationBucket>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueDepthSnapshot {
    pub queue: Queue,
    pub depth: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSnapshot {
    pub durations: Vec<StageDurationSnapshot>,
    pub queue_depths: Vec<QueueDepthSnapshot>,
    pub unknown_decimal_skips: u64,
    pub gaps: u64,
    pub gaps_resolved: u64,
    pub gaps_expired: u64,
    pub decoded_primary: u64,
    pub decoded_fallback: u64,
    pub decoded_fee_enriched: u64,
}

struct StageCounters {
    buckets: [AtomicU64; DURATION_BUCKETS_MS.len() + 1],
    count: AtomicU64,
    sum_micros: AtomicU64,
}

struct Metrics {
    stages: [StageCounters; STAGE_COUNT],
    queues: [AtomicU64; QUEUE_COUNT],
    unknown_decimal_skips: AtomicU64,
    gaps: AtomicU64,
    gaps_resolved: AtomicU64,
    gaps_expired: AtomicU64,
    decoded_primary: AtomicU64,
    decoded_fallback: AtomicU64,
    decoded_fee_enriched: AtomicU64,
}

impl Metrics {
    fn new() -> Self {
        Self {
            stages: std::array::from_fn(|_| StageCounters {
                buckets: std::array::from_fn(|_| AtomicU64::new(0)),
                count: AtomicU64::new(0),
                sum_micros: AtomicU64::new(0),
            }),
            queues: std::array::from_fn(|_| AtomicU64::new(0)),
            unknown_decimal_skips: AtomicU64::new(0),
            gaps: AtomicU64::new(0),
            gaps_resolved: AtomicU64::new(0),
            gaps_expired: AtomicU64::new(0),
            decoded_primary: AtomicU64::new(0),
            decoded_fallback: AtomicU64::new(0),
            decoded_fee_enriched: AtomicU64::new(0),
        }
    }
}

static METRICS: OnceLock<Metrics> = OnceLock::new();

fn metrics() -> &'static Metrics {
    METRICS.get_or_init(Metrics::new)
}

fn duration_bucket_index(duration: Duration) -> usize {
    DURATION_BUCKETS_MS
        .iter()
        .position(|bound| duration <= Duration::from_millis(*bound))
        .unwrap_or(DURATION_BUCKETS_MS.len())
}

/// Record a single stage duration into a fixed-width, process-level histogram.
/// The call is bounded and uses relaxed atomics only.
pub fn observe_duration(stage: Stage, duration: Duration) {
    let counters = &metrics().stages[stage.index()];
    counters.buckets[duration_bucket_index(duration)].fetch_add(1, Ordering::Relaxed);
    counters.count.fetch_add(1, Ordering::Relaxed);
    counters.sum_micros.fetch_add(
        duration.as_micros().min(u128::from(u64::MAX)) as u64,
        Ordering::Relaxed,
    );
}

/// Set the current depth of a bounded or externally managed ingest queue.
pub fn set_queue_depth(queue: Queue, depth: usize) {
    metrics().queues[queue.index()].store(depth.min(u64::MAX as usize) as u64, Ordering::Relaxed);
}

/// Count a swap skipped because its mint decimals were unavailable.
pub fn inc_unknown_decimal_skip() {
    metrics()
        .unknown_decimal_skips
        .fetch_add(1, Ordering::Relaxed);
}

/// Count a detected missing block or slot in the ingest stream.
pub fn inc_gap() {
    metrics().gaps.fetch_add(1, Ordering::Relaxed);
}

/// Count a slot gap resolved by subsequent block ingestion.
pub fn inc_gap_resolved() {
    metrics().gaps_resolved.fetch_add(1, Ordering::Relaxed);
}

/// Count slot gaps pruned when they fall past the retention floor.
pub fn add_gaps_expired(count: u64) {
    if count > 0 {
        metrics().gaps_expired.fetch_add(count, Ordering::Relaxed);
    }
}

/// Count a swap decoded by a venue-specific primary decoder.
pub fn inc_decoded_primary() {
    metrics().decoded_primary.fetch_add(1, Ordering::Relaxed);
}

/// Count a swap rescued by a Strategy B / universal SPL transfer fallback path.
pub fn inc_decoded_fallback() {
    metrics().decoded_fallback.fetch_add(1, Ordering::Relaxed);
}

/// Count a swap enriched with explicit protocol or LP fee data.
pub fn inc_decoded_fee_enriched() {
    metrics()
        .decoded_fee_enriched
        .fetch_add(1, Ordering::Relaxed);
}

pub fn snapshot() -> MetricsSnapshot {
    let metrics = metrics();
    let durations = Stage::ALL
        .iter()
        .map(|stage| {
            let counters = &metrics.stages[stage.index()];
            let mut buckets = DURATION_BUCKETS_MS
                .iter()
                .enumerate()
                .map(|(index, bound)| DurationBucket {
                    le_ms: Some(*bound),
                    count: counters.buckets[index].load(Ordering::Relaxed),
                })
                .collect::<Vec<_>>();
            buckets.push(DurationBucket {
                le_ms: None,
                count: counters.buckets[DURATION_BUCKETS_MS.len()].load(Ordering::Relaxed),
            });
            StageDurationSnapshot {
                stage: *stage,
                count: counters.count.load(Ordering::Relaxed),
                sum_micros: counters.sum_micros.load(Ordering::Relaxed),
                buckets,
            }
        })
        .collect();
    let queue_depths = Queue::ALL
        .iter()
        .map(|queue| QueueDepthSnapshot {
            queue: *queue,
            depth: metrics.queues[queue.index()].load(Ordering::Relaxed),
        })
        .collect();

    MetricsSnapshot {
        durations,
        queue_depths,
        unknown_decimal_skips: metrics.unknown_decimal_skips.load(Ordering::Relaxed),
        gaps: metrics.gaps.load(Ordering::Relaxed),
        gaps_resolved: metrics.gaps_resolved.load(Ordering::Relaxed),
        gaps_expired: metrics.gaps_expired.load(Ordering::Relaxed),
        decoded_primary: metrics.decoded_primary.load(Ordering::Relaxed),
        decoded_fallback: metrics.decoded_fallback.load(Ordering::Relaxed),
        decoded_fee_enriched: metrics.decoded_fee_enriched.load(Ordering::Relaxed),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_buckets_are_fixed_and_cover_all_observations() {
        assert_eq!(duration_bucket_index(Duration::from_millis(1)), 0);
        assert_eq!(duration_bucket_index(Duration::from_micros(1_001)), 1);
        assert_eq!(duration_bucket_index(Duration::from_millis(2)), 1);
        assert_eq!(duration_bucket_index(Duration::from_millis(5_001)), 10);

        let before = snapshot();
        let before_count = before.durations[Stage::EndToEnd.index()].count;
        observe_duration(Stage::EndToEnd, Duration::from_millis(25));
        let after = snapshot();
        let stage = &after.durations[Stage::EndToEnd.index()];
        assert_eq!(stage.count, before_count + 1);
        assert_eq!(
            stage.buckets.iter().map(|bucket| bucket.count).sum::<u64>(),
            stage.count
        );
        assert_eq!(stage.buckets[3].count, 1);
    }

    #[test]
    fn queue_depths_and_skip_counters_are_visible_in_snapshot() {
        set_queue_depth(Queue::UnresolvedSlots, 7);
        inc_unknown_decimal_skip();
        inc_gap();
        inc_decoded_primary();
        inc_decoded_fallback();
        inc_decoded_fee_enriched();
        let current = snapshot();
        assert_eq!(
            current
                .queue_depths
                .iter()
                .find(|item| item.queue == Queue::UnresolvedSlots)
                .unwrap()
                .depth,
            7
        );
        assert!(current.unknown_decimal_skips >= 1);
        assert!(current.gaps >= 1);
        assert!(current.decoded_primary >= 1);
        assert!(current.decoded_fallback >= 1);
        assert!(current.decoded_fee_enriched >= 1);
        set_queue_depth(Queue::UnresolvedSlots, 0);
    }
}
