pub mod global;
pub mod health;
pub mod proxy;
pub mod snapshot;
pub mod ws;

use crate::routes::proxy::{ProxyConfig, proxy_fallback};
use crate::state::AppState;
use axum::Router;
use axum::http::{HeaderValue, Method};
use axum::routing::{any, get};
use tower_http::compression::CompressionLayer;
use tower_http::cors::CorsLayer;
use tower_http::trace::TraceLayer;

pub fn build_router(state: AppState, cors_origin: &str) -> Router {
    let cors = match cors_origin.parse::<HeaderValue>() {
        Ok(origin) => CorsLayer::new()
            .allow_origin(origin)
            .allow_methods([Method::GET, Method::POST, Method::PATCH, Method::DELETE])
            .allow_headers([
                axum::http::header::CONTENT_TYPE,
                axum::http::header::AUTHORIZATION,
            ]),
        Err(_) => CorsLayer::permissive(),
    };

    let upstream = state.config.frontend_upstream.clone();

    let router = Router::new()
        .route("/health", get(health::health_check))
        .route("/ready", get(health::readiness_check))
        .route("/ws", get(ws::ws_handler))
        .route("/api/v1/admin/summary", get(health::admin_summary))
        .route("/api/v1/snapshot", get(snapshot::get_rest_snapshot))
        .route("/api/v1/global", get(global::get_global))
        .route("/api/v1/markets", get(snapshot::get_markets))
        .with_state(state);

    let router = if let Some(up) = upstream {
        let proxy_cfg = ProxyConfig::new(&up);
        router.fallback(any(proxy_fallback).with_state(proxy_cfg))
    } else {
        router
    };

    router
        .layer(CompressionLayer::new())
        .layer(TraceLayer::new_for_http())
        .layer(cors)
}
