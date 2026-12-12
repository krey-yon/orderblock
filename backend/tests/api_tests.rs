use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use orderblock_backend::config::AppConfig;
use orderblock_backend::db::init_db;
use orderblock_backend::decoder::damm_v2::{DAMM_V2_IDL_REVISION, DAMM_V2_PROGRAM_ID};
use orderblock_backend::decoder::dlmm::{DLMM_IDL_VERSION, DLMM_PROGRAM_ID, DLMM_SDK_COMMIT};
use orderblock_backend::routes::build_router;
use orderblock_backend::state::AppState;
use serde_json::Value;
use tower::ServiceExt;

#[tokio::test]
async fn health_and_rest_snapshot_return_expected_metadata() {
    let mut cfg = AppConfig::from_env();
    cfg.frontend_upstream = None;
    cfg.enable_ingest = false;
    let db = init_db("sqlite::memory:").await.unwrap();
    let state = AppState::initialize(cfg.clone(), db).await.unwrap();
    let app = build_router(state, "http://localhost:3000");

    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let json: Value = serde_json::from_slice(&body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["programId"], DLMM_PROGRAM_ID);
    assert_eq!(json["sdkCommit"], DLMM_SDK_COMMIT);
    assert_eq!(json["idlVersion"], DLMM_IDL_VERSION);
    assert_eq!(json["dammV2ProgramId"], DAMM_V2_PROGRAM_ID);
    assert_eq!(json["dammV2IdlVersion"], DAMM_V2_IDL_REVISION);

    let snap_res = app
        .clone()
        .oneshot(
            Request::builder()
                .uri("/api/v1/snapshot?window=1h&ranking=gainers")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(snap_res.status(), StatusCode::OK);
    let snap_bytes = snap_res.into_body().collect().await.unwrap().to_bytes();
    let snap: Value = serde_json::from_slice(&snap_bytes).unwrap();
    assert_eq!(snap["schemaVersion"], 1);
    assert_eq!(snap["window"], "1h");
    assert_eq!(
        snap["venue"],
        "Solana Mainnet · Meteora Aggregated (DLMM · DAMM v2 · DLMM Pro · DAMM v1 · DBC)"
    );

    let response = app.oneshot(Request::builder().uri("/api/v1/markets").body(Body::empty()).unwrap()).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.into_body().collect().await.unwrap().to_bytes();
    let markets: Vec<Value> = serde_json::from_slice(&body).unwrap();
    let raydium: Vec<_> = markets.iter().filter(|market| market["protocol"] == "raydium").collect();
    assert_eq!(raydium.iter().map(|market| market["id"].as_str().unwrap()).collect::<Vec<_>>(),
        ["raydium_amm_v4", "raydium_cpmm", "raydium_clmm", "raydium_launchlab", "raydium_stable"]);
}
