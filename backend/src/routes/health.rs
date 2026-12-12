use crate::analytics::IngestTelemetry;
use crate::decoder::damm_v1::DAMM_V1_PROGRAM_ID;
use crate::decoder::damm_v2::{DAMM_V2_IDL_REVISION, DAMM_V2_PROGRAM_ID};
use crate::decoder::dbc::DBC_PROGRAM_ID;
use crate::decoder::dlmm::{DLMM_IDL_VERSION, DLMM_PROGRAM_ID, DLMM_SDK_COMMIT};
use crate::decoder::dlmm_pro::DLMM_PRO_PROGRAM_ID;
use crate::state::AppState;
use axum::Json;
use axum::extract::State;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HealthResponse {
    pub status: &'static str,
    pub service: &'static str,
    pub uptime_secs: u64,
    pub cluster: String,
    pub program_id: &'static str,
    pub sdk_commit: &'static str,
    pub idl_version: &'static str,
    pub damm_v2_program_id: &'static str,
    pub damm_v2_idl_version: &'static str,
    pub dlmm_pro_program_id: &'static str,
    pub damm_v1_program_id: &'static str,
    pub dbc_program_id: &'static str,
    pub ingest: IngestTelemetry,
}

pub async fn health_check(State(state): State<AppState>) -> Json<HealthResponse> {
    let telemetry = {
        let guard = state.analytics.read().await;
        guard.telemetry.clone()
    };

    Json(HealthResponse {
        status: "ok",
        service: "orderblock-backend",
        uptime_secs: state.started_at.elapsed().as_secs(),
        cluster: state.config.solana_cluster.clone(),
        program_id: DLMM_PROGRAM_ID,
        sdk_commit: DLMM_SDK_COMMIT,
        idl_version: DLMM_IDL_VERSION,
        damm_v2_program_id: DAMM_V2_PROGRAM_ID,
        damm_v2_idl_version: DAMM_V2_IDL_REVISION,
        dlmm_pro_program_id: DLMM_PRO_PROGRAM_ID,
        damm_v1_program_id: DAMM_V1_PROGRAM_ID,
        dbc_program_id: DBC_PROGRAM_ID,
        ingest: telemetry,
    })
}
