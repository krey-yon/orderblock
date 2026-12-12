use std::env;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum CoinGeckoPlan {
    Demo,
    Pro,
}

impl CoinGeckoPlan {
    pub fn header_name(self) -> &'static str {
        match self {
            Self::Demo => "x-cg-demo-api-key",
            Self::Pro => "x-cg-pro-api-key",
        }
    }

    pub fn default_base_url(self) -> &'static str {
        match self {
            Self::Demo => "https://api.coingecko.com/api/v3",
            Self::Pro => "https://pro-api.coingecko.com/api/v3",
        }
    }
}

#[derive(Clone)]
pub struct AppConfig {
    pub addr: SocketAddr,
    pub cors_origin: String,
    pub frontend_upstream: Option<String>,
    pub database_url: String,
    pub solana_cluster: String,
    pub solana_http_url: String,
    pub solana_ws_url: String,
    pub backfill_hours: u64,
    pub backfill_baseline_minutes: u64,
    pub rpc_max_concurrency: usize,
    pub rpc_min_interval_ms: u64,
    pub skip_seed_program_accounts: bool,
    pub enable_ingest: bool,
    pub coingecko_plan: CoinGeckoPlan,
    pub coingecko_base_url: String,
    pub coingecko_api_key: Option<String>,
    pub min_liquidity_usd: f64,
    pub min_swaps_window: usize,
    pub quote_freshness_secs: i64,
    pub baseline_freshness_secs: i64,
}

impl fmt::Debug for AppConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppConfig")
            .field("addr", &self.addr)
            .field("cors_origin", &self.cors_origin)
            .field("frontend_upstream", &self.frontend_upstream)
            .field("database_url", &self.database_url)
            .field("solana_cluster", &self.solana_cluster)
            .field("solana_http_url", &self.solana_http_url)
            .field("solana_ws_url", &self.solana_ws_url)
            .field("coingecko_plan", &self.coingecko_plan)
            .field("coingecko_base_url", &self.coingecko_base_url)
            .field(
                "coingecko_api_key",
                &self.coingecko_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

impl AppConfig {
    pub fn from_env() -> Self {
        let host: IpAddr = env::var("HOST")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(IpAddr::V4(Ipv4Addr::UNSPECIFIED));

        let port: u16 = env::var("PORT")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3000);

        let cors_origin =
            env::var("CORS_ORIGIN").unwrap_or_else(|_| "http://localhost:3000".to_string());

        let frontend_upstream = env::var("FRONTEND_UPSTREAM")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "sqlite://data/orderblock.db?mode=rwc".to_string());

        let solana_cluster =
            env::var("SOLANA_CLUSTER").unwrap_or_else(|_| "mainnet-beta".to_string());

        let solana_http_url = env::var("SOLANA_HTTP_URL")
            .unwrap_or_else(|_| "https://api.mainnet-beta.solana.com".to_string());

        let solana_ws_url = env::var("SOLANA_WS_URL")
            .unwrap_or_else(|_| "wss://api.mainnet-beta.solana.com".to_string());

        let backfill_hours = env::var("BACKFILL_HOURS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(6);

        let backfill_baseline_minutes = env::var("BACKFILL_BASELINE_MINUTES")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(15);

        let rpc_max_concurrency = env::var("RPC_MAX_CONCURRENCY")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2)
            .max(1);

        let rpc_min_interval_ms = env::var("RPC_MIN_INTERVAL_MS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(350);

        let skip_seed_program_accounts = env::var("SKIP_SEED_PROGRAM_ACCOUNTS")
            .map(|v| v == "true" || v == "1")
            .unwrap_or(false);

        let enable_ingest = env::var("ENABLE_INGEST")
            .map(|v| v != "false" && v != "0")
            .unwrap_or(true);

        let coingecko_plan = match env::var("COINGECKO_PLAN")
            .unwrap_or_else(|_| "pro".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "demo" => CoinGeckoPlan::Demo,
            _ => CoinGeckoPlan::Pro,
        };

        let coingecko_base_url = env::var("COINGECKO_BASE_URL")
            .ok()
            .map(|v| v.trim().trim_end_matches('/').to_string())
            .filter(|v| !v.is_empty())
            .unwrap_or_else(|| coingecko_plan.default_base_url().to_string());

        let coingecko_api_key = env::var("COINGECKO_API_KEY")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty());

        let min_liquidity_usd = env::var("MIN_LIQUIDITY_USD")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(5_000.0);

        let min_swaps_window = env::var("MIN_SWAPS_WINDOW")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(2);

        let quote_freshness_secs = env::var("QUOTE_FRESHNESS_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(900);

        let baseline_freshness_secs = env::var("BASELINE_FRESHNESS_SECS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1800);

        Self {
            addr: SocketAddr::new(host, port),
            cors_origin,
            frontend_upstream,
            database_url,
            solana_cluster,
            solana_http_url,
            solana_ws_url,
            backfill_hours,
            backfill_baseline_minutes,
            rpc_max_concurrency,
            rpc_min_interval_ms,
            skip_seed_program_accounts,
            enable_ingest,
            coingecko_plan,
            coingecko_base_url,
            coingecko_api_key,
            min_liquidity_usd,
            min_swaps_window,
            quote_freshness_secs,
            baseline_freshness_secs,
        }
    }
}
