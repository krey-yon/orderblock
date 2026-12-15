use crate::analytics::{AdminMarketRow, CompletenessStatus, IngestTelemetry, TimeWindow};
use crate::db::database_size_bytes;
use crate::decoder::damm_v1::DAMM_V1_PROGRAM_ID;
use crate::decoder::damm_v2::{DAMM_V2_IDL_REVISION, DAMM_V2_PROGRAM_ID};
use crate::decoder::dbc::DBC_PROGRAM_ID;
use crate::decoder::dlmm::{DLMM_IDL_VERSION, DLMM_PROGRAM_ID, DLMM_SDK_COMMIT};
use crate::decoder::dlmm_pro::DLMM_PRO_PROGRAM_ID;
use crate::ingest::RpcEndpointTelemetry;
use crate::ingest::metrics::{MetricsSnapshot, Queue, snapshot};
use crate::state::AppState;
use crate::venues::market_checkpoint_id;
use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use std::sync::atomic::Ordering;

const MAX_LAST_BLOCK_AGE_SECS: u64 = 120;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProviderTelemetry {
    pub rpc_endpoints: usize,
    pub rpc_endpoint_stats: Vec<RpcEndpointTelemetry>,
    pub rpc_daily_requests: u64,
    pub rpc_daily_budget: Option<u64>,
    pub rpc_requests: u64,
    pub rpc_failures: u64,
    pub rpc_throttles: u64,
    pub coingecko_requests: u64,
    pub coingecko_failures: u64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub uptime_secs: u64,
    pub cluster: String,
    pub commitment: String,
    pub program_id: &'static str,
    pub sdk_commit: &'static str,
    pub idl_version: &'static str,
    pub damm_v2_program_id: &'static str,
    pub damm_v2_idl_version: &'static str,
    pub dlmm_pro_program_id: &'static str,
    pub damm_v1_program_id: &'static str,
    pub dbc_program_id: &'static str,
    pub ingest: IngestTelemetry,
    pub readiness: ReadinessResponse,
    pub metrics: MetricsSnapshot,
    pub providers: ProviderTelemetry,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReadinessResponse {
    pub ready: bool,
    pub reasons: Vec<&'static str>,
    pub last_block_age_secs: Option<u64>,
    pub max_last_block_age_secs: u64,
    pub unresolved_slots: u64,
    pub oldest_gap_age_secs: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct AdminSummaryQuery {
    pub window: Option<TimeWindow>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminSummaryResponse {
    pub status: &'static str,
    pub uptime_secs: u64,
    pub cluster: String,
    pub commitment: String,
    pub window: TimeWindow,
    pub seq: u64,
    pub completeness: CompletenessStatus,
    pub coverage_span_secs: Option<i64>,
    pub db_size_bytes: Option<u64>,
    pub ingest: IngestTelemetry,
    pub readiness: ReadinessResponse,
    pub providers: ProviderTelemetry,
    pub metrics: MetricsSnapshot,
    pub markets: Vec<AdminMarketRow>,
}

fn evaluate_readiness(
    ingest: &IngestTelemetry,
    ingest_enabled: bool,
    unresolved_slots: u64,
    oldest_gap_age_secs: Option<u64>,
    now_secs: i64,
) -> ReadinessResponse {
    let last_block_age_secs = (ingest.last_covered_block_time > 0).then(|| {
        now_secs
            .saturating_sub(ingest.last_covered_block_time)
            .max(0) as u64
    });
    let mut reasons = Vec::new();
    if !ingest_enabled {
        reasons.push("ingest_disabled");
    }
    if ingest.coverage_status != CompletenessStatus::Current || !ingest.backfill_complete {
        reasons.push("coverage_incomplete");
    }
    if ingest.last_covered_block_time <= 0 {
        reasons.push("no_covered_block");
    } else if last_block_age_secs.is_some_and(|age| age > MAX_LAST_BLOCK_AGE_SECS) {
        reasons.push("last_block_stale");
    }
    if ingest.pending_count > 0 {
        reasons.push("pending_signatures");
    }
    if unresolved_slots > 0 {
        reasons.push("unresolved_slots");
    }
    if !ingest.ws_connected {
        reasons.push("websocket_disconnected");
    }

    ReadinessResponse {
        ready: reasons.is_empty(),
        reasons,
        last_block_age_secs,
        max_last_block_age_secs: MAX_LAST_BLOCK_AGE_SECS,
        unresolved_slots,
        oldest_gap_age_secs,
    }
}

async fn collect_health_parts(
    state: &AppState,
) -> (
    IngestTelemetry,
    ProviderTelemetry,
    MetricsSnapshot,
    ReadinessResponse,
) {
    let telemetry = {
        let guard = state.analytics.read().await;
        guard.telemetry.clone()
    };
    let providers = ProviderTelemetry {
        rpc_endpoints: state.rpc.endpoint_count(),
        rpc_endpoint_stats: state.rpc.endpoint_telemetry(),
        rpc_daily_requests: state.rpc.daily_requests(),
        rpc_daily_budget: state.rpc.daily_credit_budget(),
        rpc_requests: telemetry
            .rpc_requests
            .max(state.rpc.request_count.load(Ordering::Relaxed)),
        rpc_failures: telemetry
            .rpc_failures
            .max(state.rpc.failure_count.load(Ordering::Relaxed)),
        rpc_throttles: telemetry
            .rpc_throttles
            .max(state.rpc.throttle_count.load(Ordering::Relaxed)),
        coingecko_requests: state.pricing.cg_requests.load(Ordering::Relaxed),
        coingecko_failures: state.pricing.cg_failures.load(Ordering::Relaxed),
    };
    let metrics = snapshot();
    let unresolved_slots = metrics
        .queue_depths
        .iter()
        .find(|queue| queue.queue == Queue::UnresolvedSlots)
        .map(|queue| queue.depth)
        .unwrap_or(0);
    let scope = market_checkpoint_id(&state.config.solana_cluster);
    let retention_slots = crate::ingest::coverage_window_secs(&state.config) as u64 * 4;
    let floor = (telemetry.last_covered_slot.max(0) as u64).saturating_sub(retention_slots);
    let oldest_gap_age_secs = crate::ingest::gaps::oldest_age_secs(&state.db, &scope, floor)
        .await
        .ok()
        .flatten();
    let readiness = evaluate_readiness(
        &telemetry,
        state.config.enable_ingest,
        unresolved_slots,
        oldest_gap_age_secs,
        chrono::Utc::now().timestamp(),
    );
    (telemetry, providers, metrics, readiness)
}

pub async fn health_check(State(state): State<AppState>) -> Json<HealthResponse> {
    let (telemetry, providers, metrics, readiness) = collect_health_parts(&state).await;

    Json(HealthResponse {
        status: "ok",
        service: "orderblock-backend",
        uptime_secs: state.started_at.elapsed().as_secs(),
        cluster: state.config.solana_cluster.clone(),
        commitment: state.config.solana_commitment.as_str().to_string(),
        program_id: DLMM_PROGRAM_ID,
        sdk_commit: DLMM_SDK_COMMIT,
        idl_version: DLMM_IDL_VERSION,
        damm_v2_program_id: DAMM_V2_PROGRAM_ID,
        damm_v2_idl_version: DAMM_V2_IDL_REVISION,
        dlmm_pro_program_id: DLMM_PRO_PROGRAM_ID,
        damm_v1_program_id: DAMM_V1_PROGRAM_ID,
        dbc_program_id: DBC_PROGRAM_ID,
        ingest: telemetry,
        readiness,
        metrics,
        providers,
    })
}

pub async fn readiness_check(
    State(state): State<AppState>,
) -> (StatusCode, Json<ReadinessResponse>) {
    let (_, _, _, readiness) = collect_health_parts(&state).await;
    let status = if readiness.ready {
        StatusCode::OK
    } else {
        StatusCode::SERVICE_UNAVAILABLE
    };
    (status, Json(readiness))
}

pub async fn admin_summary(
    State(state): State<AppState>,
    Query(query): Query<AdminSummaryQuery>,
) -> Json<AdminSummaryResponse> {
    let window = query.window.unwrap_or(TimeWindow::M5);
    let (telemetry, providers, metrics, readiness) = collect_health_parts(&state).await;
    let (seq, completeness, markets) = {
        let guard = state.analytics.read().await;
        (
            guard.seq,
            guard.telemetry.coverage_status,
            guard.admin_market_summary(window),
        )
    };
    let coverage_span_secs =
        (telemetry.last_covered_block_time > 0 && telemetry.coverage_start_time > 0).then(|| {
            telemetry
                .last_covered_block_time
                .saturating_sub(telemetry.coverage_start_time)
                .max(0)
        });
    let db_size_bytes = database_size_bytes(&state.config.database_url);

    Json(AdminSummaryResponse {
        status: "ok",
        uptime_secs: state.started_at.elapsed().as_secs(),
        cluster: state.config.solana_cluster.clone(),
        commitment: state.config.solana_commitment.as_str().to_string(),
        window,
        seq,
        completeness,
        coverage_span_secs,
        db_size_bytes,
        ingest: telemetry,
        readiness,
        providers,
        metrics,
        markets,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn telemetry() -> IngestTelemetry {
        IngestTelemetry {
            ws_connected: true,
            backfill_complete: true,
            coverage_status: CompletenessStatus::Current,
            coverage_start_time: 1_000,
            last_covered_slot: 500,
            last_covered_block_time: 1_900,
            pending_count: 0,
            queue_age_ms: 0,
            rpc_throttles: 0,
            rpc_requests: 0,
            rpc_failures: 0,
            unknown_variants_count: 0,
            swaps_retained: 1,
            pools_known: 1,
            mints_known: 2,
        }
    }

    #[test]
    fn readiness_requires_current_coverage_fresh_block_and_clear_unresolved_slots() {
        let ready = evaluate_readiness(&telemetry(), true, 0, None, 2_000);
        assert!(ready.ready);
        assert_eq!(ready.last_block_age_secs, Some(100));

        let stale = evaluate_readiness(&telemetry(), true, 0, None, 2_021);
        assert!(!stale.ready);
        assert!(stale.reasons.contains(&"last_block_stale"));

        let unresolved = evaluate_readiness(&telemetry(), true, 3, Some(18), 2_000);
        assert!(!unresolved.ready);
        assert!(unresolved.reasons.contains(&"unresolved_slots"));
        assert_eq!(unresolved.oldest_gap_age_secs, Some(18));

        let mut partial = telemetry();
        partial.coverage_status = CompletenessStatus::Partial;
        partial.backfill_complete = false;
        let partial = evaluate_readiness(&partial, true, 0, None, 2_000);
        assert!(!partial.ready);
        assert!(partial.reasons.contains(&"coverage_incomplete"));
    }

    #[test]
    fn readiness_reports_missing_block_and_disabled_ingest() {
        let mut missing = telemetry();
        missing.last_covered_block_time = 0;
        let readiness = evaluate_readiness(&missing, false, 0, None, 2_000);
        assert!(!readiness.ready);
        assert!(readiness.reasons.contains(&"no_covered_block"));
        assert!(readiness.reasons.contains(&"ingest_disabled"));
        assert_eq!(readiness.last_block_age_secs, None);
    }
}
