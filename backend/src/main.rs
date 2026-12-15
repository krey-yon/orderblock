use orderblock_backend::config::AppConfig;
use orderblock_backend::db::init_db;
use orderblock_backend::ingest::spawn_ingest_pipeline;
use orderblock_backend::routes::build_router;
use orderblock_backend::state::AppState;
use tokio::net::TcpListener;
use tracing::info;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();
    // Also load the backend-local file when launched from the repository root (for example via
    // `cargo run --manifest-path backend/Cargo.toml`). Existing process variables keep priority.
    let backend_env = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(".env");
    if backend_env.is_file() {
        let _ = dotenvy::from_path(backend_env);
    }

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("orderblock_backend=info,tower_http=warn")),
        )
        .init();

    let config = AppConfig::from_env();
    let db = init_db(&config.database_url)
        .await
        .expect("failed to initialize SQLite WAL database and migrations");

    let state = AppState::initialize(config.clone(), db)
        .await
        .expect("failed to initialize application state");

    spawn_ingest_pipeline(
        config.clone(),
        state.rpc.clone(),
        state.db.clone(),
        state.analytics.clone(),
        state.pricing.clone(),
        state.notify_tx.clone(),
    );

    let app = build_router(state, &config.cors_origin);

    let listener = TcpListener::bind(config.addr)
        .await
        .expect("failed to bind TCP listener");

    info!(addr = %config.addr, frontend = ?config.frontend_upstream, "orderblock-backend listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .expect("server exited with error");
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    info!("shutdown signal received, draining connections");
}
