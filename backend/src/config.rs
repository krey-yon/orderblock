use std::collections::HashSet;
use std::env;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SolanaCommitment {
    Finalized,
    Confirmed,
}

impl SolanaCommitment {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Finalized => "finalized",
            Self::Confirmed => "confirmed",
        }
    }
}

fn parse_solana_commitment(raw: Option<&str>) -> SolanaCommitment {
    match raw
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_lowercase)
        .as_deref()
    {
        Some("confirmed") => SolanaCommitment::Confirmed,
        _ => SolanaCommitment::Finalized,
    }
}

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
    pub solana_commitment: SolanaCommitment,
    pub solana_http_url: String,
    pub solana_http_urls: Vec<String>,
    pub solana_ws_url: String,
    pub solana_ws_urls: Vec<String>,
    pub backfill_hours: u64,
    pub backfill_baseline_minutes: u64,
    pub rpc_max_concurrency: usize,
    pub rpc_min_interval_ms: u64,
    pub rpc_global_max_rps: Option<u64>,
    pub rpc_daily_credit_budget: Option<u64>,
    pub db_retention_hours: u64,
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
        let http_urls: Vec<String> = self
            .solana_http_urls
            .iter()
            .map(|u| redact_url(u))
            .collect();
        let ws_urls: Vec<String> = self.solana_ws_urls.iter().map(|u| redact_url(u)).collect();
        f.debug_struct("AppConfig")
            .field("addr", &self.addr)
            .field("cors_origin", &self.cors_origin)
            .field("frontend_upstream", &self.frontend_upstream)
            .field("database_url", &self.database_url)
            .field("solana_cluster", &self.solana_cluster)
            .field("solana_commitment", &self.solana_commitment)
            .field("solana_http_url", &redact_url(&self.solana_http_url))
            .field("solana_http_urls", &http_urls)
            .field("solana_ws_url", &redact_url(&self.solana_ws_url))
            .field("solana_ws_urls", &ws_urls)
            .field("rpc_global_max_rps", &self.rpc_global_max_rps)
            .field("rpc_daily_credit_budget", &self.rpc_daily_credit_budget)
            .field("db_retention_hours", &self.db_retention_hours)
            .field("coingecko_plan", &self.coingecko_plan)
            .field("coingecko_base_url", &self.coingecko_base_url)
            .field(
                "coingecko_api_key",
                &self.coingecko_api_key.as_ref().map(|_| "[REDACTED]"),
            )
            .finish()
    }
}

pub(crate) fn redact_url(url: &str) -> String {
    if let Some((prefix, _)) = url.split_once('?') {
        format!("{prefix}?[REDACTED]")
    } else {
        url.to_string()
    }
}

fn parse_csv_dedup(raw: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for part in raw.split(',') {
        let trimmed = part.trim();
        if !trimmed.is_empty() && seen.insert(trimmed.to_string()) {
            out.push(trimmed.to_string());
        }
    }
    out
}

fn parse_optional_positive_u64(raw: Option<&str>) -> Option<u64> {
    raw.map(str::trim)
        .filter(|s| !s.is_empty())
        .and_then(|s| s.parse::<u64>().ok())
        .filter(|&v| v > 0)
}

fn resolve_db_retention_hours(raw: Option<&str>, backfill_hours: u64) -> u64 {
    parse_optional_positive_u64(raw).unwrap_or_else(|| (backfill_hours + 2).max(8))
}

fn resolve_rpc_urls(
    urls_csv: Option<&str>,
    helius_keys_csv: Option<&str>,
    single_url: Option<&str>,
    default_url: &str,
    helius_scheme: &str,
    cluster: &str,
) -> Vec<String> {
    if let Some(csv) = urls_csv {
        let urls = parse_csv_dedup(csv);
        if !urls.is_empty() {
            return urls;
        }
    }

    if let Some(keys_csv) = helius_keys_csv {
        let keys = parse_csv_dedup(keys_csv);
        if !keys.is_empty() {
            let subdomain = if cluster.eq_ignore_ascii_case("devnet") {
                "devnet"
            } else {
                "mainnet"
            };
            return keys
                .into_iter()
                .map(|key| format!("{helius_scheme}://{subdomain}.helius-rpc.com/?api-key={key}"))
                .collect();
        }
    }

    if let Some(single) = single_url.map(str::trim).filter(|s| !s.is_empty()) {
        return vec![single.to_string()];
    }

    vec![default_url.to_string()]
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
        let solana_commitment =
            parse_solana_commitment(env::var("SOLANA_COMMITMENT").ok().as_deref());

        let helius_keys_csv = env::var("HELIUS_API_KEYS").ok();
        let http_urls_csv = env::var("SOLANA_HTTP_URLS").ok();
        let ws_urls_csv = env::var("SOLANA_WS_URLS").ok();
        let single_http_url = env::var("SOLANA_HTTP_URL").ok();
        let single_ws_url = env::var("SOLANA_WS_URL").ok();

        let solana_http_urls = resolve_rpc_urls(
            http_urls_csv.as_deref(),
            helius_keys_csv.as_deref(),
            single_http_url.as_deref(),
            "https://api.mainnet-beta.solana.com",
            "https",
            &solana_cluster,
        );
        let solana_ws_urls = resolve_rpc_urls(
            ws_urls_csv.as_deref(),
            helius_keys_csv.as_deref(),
            single_ws_url.as_deref(),
            "wss://api.mainnet-beta.solana.com",
            "wss",
            &solana_cluster,
        );

        let solana_http_url = solana_http_urls[0].clone();
        let solana_ws_url = solana_ws_urls[0].clone();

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

        let rpc_global_max_rps =
            parse_optional_positive_u64(env::var("RPC_GLOBAL_MAX_RPS").ok().as_deref());
        let rpc_daily_credit_budget =
            parse_optional_positive_u64(env::var("RPC_DAILY_CREDIT_BUDGET").ok().as_deref());
        let db_retention_hours = resolve_db_retention_hours(
            env::var("DB_RETENTION_HOURS").ok().as_deref(),
            backfill_hours,
        );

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
            solana_commitment,
            solana_http_url,
            solana_http_urls,
            solana_ws_url,
            solana_ws_urls,
            backfill_hours,
            backfill_baseline_minutes,
            rpc_max_concurrency,
            rpc_min_interval_ms,
            rpc_global_max_rps,
            rpc_daily_credit_budget,
            db_retention_hours,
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

#[cfg(test)]
mod tests {
    use super::{
        SolanaCommitment, parse_optional_positive_u64, parse_solana_commitment, redact_url,
        resolve_db_retention_hours, resolve_rpc_urls,
    };

    #[test]
    fn parses_urls_csv_with_trimming_empty_skips_and_dedup() {
        let urls = resolve_rpc_urls(
            Some(" https://rpc1.example , , https://rpc2.example, https://rpc1.example , "),
            Some("k1,k2"),
            Some("https://single.example"),
            "https://default.example",
            "https",
            "mainnet-beta",
        );
        assert_eq!(
            urls,
            vec![
                "https://rpc1.example".to_string(),
                "https://rpc2.example".to_string(),
            ]
        );
    }

    #[test]
    fn expands_helius_keys_for_mainnet_and_devnet() {
        let mainnet_http = resolve_rpc_urls(
            None,
            Some(" k1 , k2 , k1 "),
            Some("https://single.example"),
            "https://default.example",
            "https",
            "mainnet-beta",
        );
        assert_eq!(
            mainnet_http,
            vec![
                "https://mainnet.helius-rpc.com/?api-key=k1".to_string(),
                "https://mainnet.helius-rpc.com/?api-key=k2".to_string(),
            ]
        );

        let devnet_ws = resolve_rpc_urls(
            Some(" , "),
            Some("k1,k2"),
            None,
            "wss://default.example",
            "wss",
            "devnet",
        );
        assert_eq!(
            devnet_ws,
            vec![
                "wss://devnet.helius-rpc.com/?api-key=k1".to_string(),
                "wss://devnet.helius-rpc.com/?api-key=k2".to_string(),
            ]
        );
    }

    #[test]
    fn respects_url_precedence_order() {
        let from_urls = resolve_rpc_urls(
            Some("https://a.example"),
            Some("k1"),
            Some("https://single.example"),
            "https://default.example",
            "https",
            "mainnet-beta",
        );
        assert_eq!(from_urls, vec!["https://a.example"]);

        let from_keys = resolve_rpc_urls(
            None,
            Some("k1"),
            Some("https://single.example"),
            "https://default.example",
            "https",
            "mainnet-beta",
        );
        assert_eq!(
            from_keys,
            vec!["https://mainnet.helius-rpc.com/?api-key=k1"]
        );

        let from_single = resolve_rpc_urls(
            None,
            None,
            Some("  https://single.example  "),
            "https://default.example",
            "https",
            "mainnet-beta",
        );
        assert_eq!(from_single, vec!["https://single.example"]);

        let from_default = resolve_rpc_urls(
            None,
            Some(" , "),
            Some("   "),
            "https://default.example",
            "https",
            "mainnet-beta",
        );
        assert_eq!(from_default, vec!["https://default.example"]);
    }

    #[test]
    fn redacts_query_parameters_only_when_present() {
        assert_eq!(
            redact_url("https://mainnet.helius-rpc.com/?api-key=secret"),
            "https://mainnet.helius-rpc.com/?[REDACTED]"
        );
        assert_eq!(
            redact_url("https://api.mainnet-beta.solana.com"),
            "https://api.mainnet-beta.solana.com"
        );
    }

    #[test]
    fn parses_budget_and_retention_defaults_and_overrides() {
        assert_eq!(parse_optional_positive_u64(None), None);
        assert_eq!(parse_optional_positive_u64(Some("")), None);
        assert_eq!(parse_optional_positive_u64(Some("0")), None);
        assert_eq!(parse_optional_positive_u64(Some(" 30 ")), Some(30));

        assert_eq!(resolve_db_retention_hours(None, 6), 8);
        assert_eq!(resolve_db_retention_hours(None, 12), 14);
        assert_eq!(resolve_db_retention_hours(Some("0"), 6), 8);
        assert_eq!(resolve_db_retention_hours(Some("24"), 6), 24);
    }

    #[test]
    fn parses_solana_commitment_with_safe_finalized_default() {
        assert_eq!(parse_solana_commitment(None), SolanaCommitment::Finalized);
        assert_eq!(
            parse_solana_commitment(Some("")),
            SolanaCommitment::Finalized
        );
        assert_eq!(
            parse_solana_commitment(Some("finalized")),
            SolanaCommitment::Finalized
        );
        assert_eq!(
            parse_solana_commitment(Some("processed")),
            SolanaCommitment::Finalized
        );
        assert_eq!(
            parse_solana_commitment(Some("confirmed")),
            SolanaCommitment::Confirmed
        );
        assert_eq!(
            parse_solana_commitment(Some(" CONFIRMED ")),
            SolanaCommitment::Confirmed
        );
        assert_eq!(SolanaCommitment::Confirmed.as_str(), "confirmed");
        assert_eq!(SolanaCommitment::Finalized.as_str(), "finalized");
    }
}
