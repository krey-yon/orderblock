mod orca_catalog;

use crate::config::{AppConfig, CoinGeckoPlan};
use crate::db::{
    MintRow, PoolRow, insert_quote_points, load_quote_history_since, update_mint_metadata,
    upsert_catalog_pool,
};
use serde::Deserialize;
use sqlx::SqlitePool;
use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use tokio::sync::RwLock;
use tracing::{debug, info, warn};

pub const USDC_MINT: &str = "EPjFWdd5AufqSSqeM2qN1xzybapC8G4wEGGkZwyTDt1v";
pub const USDT_MINT: &str = "Es9vMFrzaCERmJfrF4H2FYD4KCoNkY11McCe8BenwNYB";
pub const WSOL_MINT: &str = "So11111111111111111111111111111111111111112";

const QUOTE_PRIORITY: &[(&str, &str, &str, u8)] = &[
    (USDC_MINT, "usd-coin", "USDC", 6),
    (USDT_MINT, "tether", "USDT", 6),
    (WSOL_MINT, "solana", "SOL", 9),
];

pub fn quote_priority_rank(mint: &str) -> Option<usize> {
    QUOTE_PRIORITY.iter().position(|(m, _, _, _)| *m == mint)
}

pub fn is_quote_mint(mint: &str) -> bool {
    quote_priority_rank(mint).is_some()
}

pub fn quote_symbol(mint: &str) -> Option<&'static str> {
    QUOTE_PRIORITY
        .iter()
        .find(|(m, _, _, _)| *m == mint)
        .map(|(_, _, sym, _)| *sym)
}

#[derive(Debug, Clone)]
pub struct PricedSwapInfo {
    pub quote_mint: Option<String>,
    pub usd_amount: Option<f64>,
    pub quote_price_usd: Option<f64>,
    pub quote_source: Option<String>,
    pub quote_age_secs: Option<i64>,
    pub is_priced: bool,
}

type QuoteSeriesMap = HashMap<String, BTreeMap<i64, (f64, String)>>;

#[derive(Debug, Clone, Copy)]
pub struct SwapPricingInput<'a> {
    pub mint_in: &'a str,
    pub raw_amount_in: u64,
    pub decimals_in: u8,
    pub mint_out: &'a str,
    pub raw_amount_out: u64,
    pub decimals_out: u8,
    pub block_time: i64,
}

#[derive(Clone)]
pub struct PricingEngine {
    http: reqwest::Client,
    base_url: String,
    plan: CoinGeckoPlan,
    api_key: Option<String>,
    quote_freshness_secs: i64,
    // mint -> (ts_secs -> (price_usd, source))
    quote_series: Arc<RwLock<QuoteSeriesMap>>,
    // Earliest retry time per mint, including short cooldowns for provider misses.
    metadata_next_fetch: Arc<RwLock<HashMap<String, i64>>>,
    pool_liquidity_fetched_at: Arc<RwLock<HashMap<String, i64>>>,
    pub cg_requests: Arc<AtomicU64>,
    pub cg_failures: Arc<AtomicU64>,
}

impl PricingEngine {
    pub fn new(config: &AppConfig) -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(15))
            .build()
            .expect("reqwest client");

        Self {
            http,
            base_url: config.coingecko_base_url.clone(),
            plan: config.coingecko_plan,
            api_key: config.coingecko_api_key.clone(),
            quote_freshness_secs: config.quote_freshness_secs,
            quote_series: Arc::new(RwLock::new(HashMap::new())),
            metadata_next_fetch: Arc::new(RwLock::new(HashMap::new())),
            pool_liquidity_fetched_at: Arc::new(RwLock::new(HashMap::new())),
            cg_requests: Arc::new(AtomicU64::new(0)),
            cg_failures: Arc::new(AtomicU64::new(0)),
        }
    }

    async fn cg_send(
        &self,
        request: reqwest::RequestBuilder,
    ) -> Result<reqwest::Response, reqwest::Error> {
        self.cg_requests.fetch_add(1, Ordering::Relaxed);
        match request.send().await {
            Ok(resp) => {
                if !resp.status().is_success() {
                    self.cg_failures.fetch_add(1, Ordering::Relaxed);
                }
                Ok(resp)
            }
            Err(err) => {
                self.cg_failures.fetch_add(1, Ordering::Relaxed);
                Err(err)
            }
        }
    }

    pub async fn warm_from_db(&self, db: &SqlitePool, min_ts_secs: i64) -> Result<(), sqlx::Error> {
        let rows = load_quote_history_since(db, min_ts_secs).await?;
        let mut guard = self.quote_series.write().await;
        for (mint, ts, price, source) in rows {
            guard.entry(mint).or_default().insert(ts, (price, source));
        }
        Ok(())
    }

    /// Seed baseline quote series directly in tests or offline environments.
    pub async fn insert_quote_observation(
        &self,
        mint: &str,
        ts_secs: i64,
        price_usd: f64,
        source: &str,
    ) {
        let mut guard = self.quote_series.write().await;
        guard
            .entry(mint.to_string())
            .or_default()
            .insert(ts_secs, (price_usd, source.to_string()));
    }

    /// Fetch 24h timestamped USD history for base quote mints (SOL, USDC, USDT) from CoinGecko.
    pub async fn refresh_base_quotes(&self, db: &SqlitePool) {
        let Some(key) = self.api_key.as_ref() else {
            return;
        };

        #[derive(Deserialize)]
        struct MarketChartResponse {
            prices: Vec<[f64; 2]>,
        }

        let source_name = match self.plan {
            CoinGeckoPlan::Pro => "coingecko_pro_chart",
            CoinGeckoPlan::Demo => "coingecko_demo_chart",
        };

        let mut db_points = Vec::new();
        for (mint, cg_id, _, _) in QUOTE_PRIORITY {
            let url = format!(
                "{}/coins/{cg_id}/market_chart?vs_currency=usd&days=1",
                self.base_url
            );
            let resp = self
                .cg_send(self.http.get(&url).header(self.plan.header_name(), key))
                .await;

            match resp {
                Ok(r) if r.status().is_success() => {
                    if let Ok(parsed) = r.json::<MarketChartResponse>().await {
                        let mut guard = self.quote_series.write().await;
                        let map = guard.entry((*mint).to_string()).or_default();
                        for [ts_ms, price] in parsed.prices {
                            if price > 0.0 && price.is_finite() {
                                let ts_secs = (ts_ms / 1000.0).round() as i64;
                                map.insert(ts_secs, (price, source_name.to_string()));
                                db_points.push((
                                    (*mint).to_string(),
                                    ts_secs,
                                    price,
                                    source_name.to_string(),
                                ));
                            }
                        }
                        debug!(
                            mint = *mint,
                            count = map.len(),
                            "refreshed CoinGecko quote series"
                        );
                    }
                }
                Ok(r) => {
                    warn!(status = %r.status(), cg_id = *cg_id, "CoinGecko market_chart error");
                }
                Err(err) => {
                    warn!(error = %err, cg_id = *cg_id, "CoinGecko market_chart request failed");
                }
            }
        }

        if let Err(err) = insert_quote_points(db, &db_points).await {
            warn!(error = %err, "failed to persist CoinGecko quote history");
        }
    }

    /// Batch-fetch token metadata + spot USD check from CoinGecko onchain multi-token endpoint (max 30 per call).
    pub async fn enrich_mints_batch(
        &self,
        db: &SqlitePool,
        mints: &[(String, Option<u8>)],
        now_secs: i64,
    ) -> Vec<MintRow> {
        let Some(key) = self.api_key.as_ref() else {
            return Vec::new();
        };

        let mut due: Vec<(String, Option<u8>)> = Vec::new();
        {
            let fetched = self.metadata_next_fetch.read().await;
            for (mint, dec) in mints {
                if now_secs >= fetched.get(mint).copied().unwrap_or(0) {
                    due.push((mint.clone(), *dec));
                }
            }
        }

        if due.is_empty() {
            return Vec::new();
        }

        #[derive(Deserialize)]
        struct MultiTokenResponse {
            #[serde(default)]
            data: Vec<MultiTokenItem>,
        }

        #[derive(Deserialize)]
        struct MultiTokenItem {
            attributes: MultiTokenAttributes,
        }

        #[derive(Deserialize)]
        struct MultiTokenAttributes {
            address: String,
            name: Option<String>,
            symbol: Option<String>,
            decimals: Option<u8>,
            image_url: Option<String>,
            coingecko_coin_id: Option<String>,
            price_usd: Option<String>,
            total_reserve_in_usd: Option<String>,
            market_cap_usd: Option<String>,
        }

        let mut updated_rows = Vec::new();
        for chunk in due.chunks(30) {
            let joined = chunk
                .iter()
                .map(|(m, _)| m.as_str())
                .collect::<Vec<_>>()
                .join(",");
            let url = format!(
                "{}/onchain/networks/solana/tokens/multi/{joined}",
                self.base_url
            );

            let resp = self
                .cg_send(self.http.get(&url).header(self.plan.header_name(), key))
                .await;

            match resp {
                Ok(r) if r.status().is_success() => {
                    if let Ok(body) = r.json::<MultiTokenResponse>().await {
                        for item in body.data {
                            let attr = item.attributes;
                            // On-chain decimals take precedence over provider metadata.
                            let Some((_, known)) =
                                chunk.iter().find(|(mint, _)| *mint == attr.address)
                            else {
                                continue;
                            };
                            let Some(decimals) = known.or(attr.decimals) else {
                                continue;
                            };
                            let spot = attr
                                .price_usd
                                .as_deref()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|v| v.is_finite() && *v > 0.0);
                            let liq = attr
                                .total_reserve_in_usd
                                .as_deref()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|v| v.is_finite() && *v >= 0.0);
                            let mcap = attr
                                .market_cap_usd
                                .as_deref()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|v| v.is_finite() && *v >= 0.0);

                            let _ = update_mint_metadata(
                                db,
                                &attr.address,
                                decimals,
                                attr.symbol.as_deref(),
                                attr.name.as_deref(),
                                None,
                                attr.image_url.as_deref(),
                                attr.coingecko_coin_id.as_deref(),
                                spot,
                                liq,
                                mcap,
                                now_secs,
                            )
                            .await;

                            updated_rows.push(MintRow {
                                mint_pubkey: attr.address,
                                decimals,
                                token_program: "spl-token".to_string(),
                                symbol: attr.symbol,
                                name: attr.name,
                                category: None,
                                image_url: attr.image_url,
                                coingecko_id: attr.coingecko_coin_id,
                                spot_price_usd: spot,
                                liquidity_usd: liq,
                                market_cap_usd: mcap,
                                metadata_updated_at: Some(now_secs),
                            });
                        }
                    }
                }
                Ok(r) => {
                    warn!(status = %r.status(), "CoinGecko multi-token batch returned non-200");
                }
                Err(err) => {
                    warn!(error = %err, "CoinGecko multi-token batch request failed");
                }
            }
        }

        let mut fetched = self.metadata_next_fetch.write().await;
        for (mint, _) in due {
            fetched
                .entry(mint)
                .and_modify(|time| *time = (*time).max(now_secs + 30))
                .or_insert(now_secs + 30);
        }
        for row in &updated_rows {
            fetched.insert(row.mint_pubkey.clone(), now_secs + 300);
        }
        updated_rows
    }

    /// Fetch cached CoinGecko pool liquidity context (`reserve_in_usd`) for a DLMM pool (max once per 5m per pool).
    pub async fn fetch_pool_liquidity(&self, pool_pubkey: &str, now_secs: i64) -> Option<f64> {
        let key = self.api_key.as_ref()?;
        {
            let cache = self.pool_liquidity_fetched_at.read().await;
            if let Some(&last) = cache.get(pool_pubkey)
                && now_secs - last < 300
            {
                return None;
            }
        }
        {
            let mut cache = self.pool_liquidity_fetched_at.write().await;
            cache.insert(pool_pubkey.to_string(), now_secs);
        }

        #[derive(Deserialize)]
        struct PoolResp {
            data: Option<PoolData>,
        }
        #[derive(Deserialize)]
        struct PoolData {
            attributes: PoolAttr,
        }
        #[derive(Deserialize)]
        struct PoolAttr {
            reserve_in_usd: Option<String>,
        }

        let url = format!(
            "{}/onchain/networks/solana/pools/{pool_pubkey}",
            self.base_url
        );
        let resp = self
            .cg_send(self.http.get(&url).header(self.plan.header_name(), key))
            .await
            .ok()?;

        if !resp.status().is_success() {
            return None;
        }
        let parsed = resp.json::<PoolResp>().await.ok()?;
        parsed
            .data?
            .attributes
            .reserve_in_usd?
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite() && *v >= 0.0)
    }

    /// Seed Solana DEX pools, tokens, and
    /// verified CoinGecko sector categories into SQLite + analytics.
    /// Provider volumes/returns are NEVER used in local calculations.
    pub async fn sync_dex_catalog(&self, db: &SqlitePool) -> (Vec<PoolRow>, Vec<MintRow>) {
        let Some(key) = self.api_key.as_ref() else {
            return (Vec::new(), Vec::new());
        };
        let now_secs = chrono::Utc::now().timestamp();

        // 1. Fetch verified CoinGecko category memberships (`coingecko_id -> SECTOR`).
        #[derive(Deserialize)]
        struct MarketCoin {
            id: String,
        }
        const VERIFIED_CATEGORIES: &[(&str, &str)] = &[
            ("stablecoins", "STABLE"),
            ("liquid-staking-tokens", "LST"),
            ("solana-meme-coins", "MEME"),
            ("artificial-intelligence", "AI"),
            ("depin", "DEPIN"),
            ("gaming", "GAMING"),
            ("decentralized-finance-defi", "DEFI"),
            ("layer-1", "INFRA"),
        ];
        let mut category_by_cg_id: HashMap<String, String> = HashMap::new();
        for (cg_slug, label) in VERIFIED_CATEGORIES {
            let url = format!(
                "{}/coins/markets?vs_currency=usd&category={cg_slug}&order=market_cap_desc&per_page=150&page=1",
                self.base_url
            );
            if let Ok(resp) = self
                .cg_send(self.http.get(&url).header(self.plan.header_name(), key))
                .await
                && resp.status().is_success()
                && let Ok(coins) = resp.json::<Vec<MarketCoin>>().await
            {
                for coin in coins {
                    category_by_cg_id
                        .entry(coin.id)
                        .or_insert_with(|| (*label).to_string());
                }
            }
            tokio::time::sleep(std::time::Duration::from_millis(40)).await;
        }

        // 2. Use the provider’s Solana DEX slugs for pool metadata only.
        #[derive(Deserialize)]
        struct DexPoolsResp {
            #[serde(default)]
            data: Vec<DexPoolItem>,
            #[serde(default)]
            included: Vec<DexIncludedItem>,
        }
        #[derive(Deserialize)]
        struct DexPoolItem {
            attributes: DexPoolAttr,
            relationships: Option<DexPoolRels>,
        }
        #[derive(Deserialize)]
        struct DexPoolAttr {
            address: String,
            reserve_in_usd: Option<String>,
            base_token_price_usd: Option<String>,
        }
        #[derive(Deserialize)]
        struct DexPoolRels {
            base_token: Option<RelWrapper>,
            quote_token: Option<RelWrapper>,
        }
        #[derive(Deserialize)]
        struct RelWrapper {
            data: Option<RelId>,
        }
        #[derive(Deserialize)]
        struct RelId {
            id: String,
        }
        #[derive(Deserialize)]
        struct DexIncludedItem {
            #[serde(rename = "type")]
            kind: String,
            attributes: DexTokenAttr,
        }
        #[derive(Deserialize)]
        struct DexTokenAttr {
            address: String,
            decimals: Option<u8>,
            symbol: Option<String>,
            name: Option<String>,
            image_url: Option<String>,
            coingecko_coin_id: Option<String>,
        }

        let mut pools_out: Vec<PoolRow> = Vec::new();
        let mut mints_map: HashMap<String, MintRow> = HashMap::new();
        let mut token_spot_hints: HashMap<String, f64> = HashMap::new();
        let mut token_liq_max: HashMap<String, f64> = HashMap::new();

        for (dex_slug, venue) in [
            ("meteora", "dlmm"),
            ("meteora-damm-v2", "damm_v2"),
            ("meteora-dlmm-pro", "dlmm_pro"),
            ("meteora-dbc", "dbc"),
            ("raydium-clmm", "raydium_clmm"),
            ("raydium-launchlab", "raydium_launchlab"),
            ("pumpswap", "pumpswap"),
            ("manifest", "manifest"),
            ("humidifi", "humidifi"),
            ("zerofi", "zerofi"),
            ("byreal", "byreal"),
            ("pancakeswap-v3-solana", "pancakeswap"),
            ("metadao", "metadao"),
            ("hadron", "hadron"),
            ("jup-lend-amm", "juplend"),
            ("saros-amm", "saros_amm"),
            ("saros-dlmm", "saros_dlmm"),
            ("fluxbeam", "fluxbeam"),
            ("dexlab", "dexlab"),
            ("defituna", "defituna"),
        ] {
            // Bound new catalog requests to one page per DEX per refresh.
            let pages = if dex_slug.starts_with("meteora") {
                4
            } else {
                1
            };
            for page in 1..=pages {
                let url = format!(
                    "{}/onchain/networks/solana/dexes/{dex_slug}/pools?page={page}&sort=h24_volume_usd_desc&include=base_token,quote_token",
                    self.base_url
                );
                let resp = self
                    .cg_send(self.http.get(&url).header(self.plan.header_name(), key))
                    .await;

                match resp {
                    Ok(r) if r.status().is_success() => {
                        let Ok(parsed) = r.json::<DexPoolsResp>().await else {
                            break;
                        };
                        if parsed.data.is_empty() {
                            break;
                        }

                        for inc in parsed.included {
                            if inc.kind != "token" || inc.attributes.address.is_empty() {
                                continue;
                            }
                            let mint = inc.attributes.address;
                            let cat = inc
                                .attributes
                                .coingecko_coin_id
                                .as_ref()
                                .and_then(|id| category_by_cg_id.get(id).cloned())
                                .or_else(|| match mint.as_str() {
                                    USDC_MINT | USDT_MINT => Some("STABLE".to_string()),
                                    WSOL_MINT => Some("INFRA".to_string()),
                                    _ => None,
                                });
                            let Some(decimals) = inc.attributes.decimals else {
                                continue;
                            };
                            mints_map.insert(
                                mint.clone(),
                                MintRow {
                                    mint_pubkey: mint,
                                    decimals,
                                    token_program: "spl-token".to_string(),
                                    symbol: inc.attributes.symbol,
                                    name: inc.attributes.name,
                                    category: cat,
                                    image_url: inc.attributes.image_url,
                                    coingecko_id: inc.attributes.coingecko_coin_id,
                                    spot_price_usd: None,
                                    liquidity_usd: None,
                                    market_cap_usd: None,
                                    metadata_updated_at: Some(now_secs),
                                },
                            );
                        }

                        let source = format!("coingecko_{dex_slug}");
                        for pool_item in parsed.data {
                            let rels = pool_item.relationships.as_ref();
                            let base_id = rels
                                .and_then(|r| r.base_token.as_ref())
                                .and_then(|w| w.data.as_ref())
                                .map(|d| d.id.trim_start_matches("solana_").to_string())
                                .unwrap_or_default();
                            let quote_id = rels
                                .and_then(|r| r.quote_token.as_ref())
                                .and_then(|w| w.data.as_ref())
                                .map(|d| d.id.trim_start_matches("solana_").to_string())
                                .unwrap_or_default();
                            if base_id.is_empty() || quote_id.is_empty() {
                                continue;
                            }

                            let liq = pool_item
                                .attributes
                                .reserve_in_usd
                                .as_deref()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|v| v.is_finite() && *v >= 0.0);
                            if let Some(l) = liq {
                                token_liq_max
                                    .entry(base_id.clone())
                                    .and_modify(|cur| *cur = cur.max(l))
                                    .or_insert(l);
                            }
                            if let Some(px) = pool_item
                                .attributes
                                .base_token_price_usd
                                .as_deref()
                                .and_then(|s| s.parse::<f64>().ok())
                                .filter(|v| v.is_finite() && *v > 0.0)
                            {
                                token_spot_hints.entry(base_id.clone()).or_insert(px);
                            }

                            let _ = upsert_catalog_pool(
                                db,
                                &pool_item.attributes.address,
                                venue,
                                &base_id,
                                &quote_id,
                                liq,
                                &source,
                                now_secs,
                            )
                            .await;

                            pools_out.push(PoolRow {
                                pool_pubkey: pool_item.attributes.address,
                                venue: venue.to_string(),
                                token_x_mint: base_id,
                                token_y_mint: quote_id,
                                reserve_x: String::new(),
                                reserve_y: String::new(),
                                bin_step: 0,
                                active_id: 0,
                                pair_type: 0,
                                token_x_program_flag: 0,
                                token_y_program_flag: 0,
                                liquidity_usd: liq,
                                source: source.clone(),
                                updated_at: now_secs,
                            });
                        }
                    }
                    Ok(r) => {
                        warn!(dex = dex_slug, page, status = %r.status(), "CoinGecko DEX catalog non-200");
                        break;
                    }
                    Err(err) => {
                        warn!(dex = dex_slug, page, error = %err, "CoinGecko DEX catalog request failed");
                        break;
                    }
                }
                tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            }
        }

        let mut mints_out = Vec::with_capacity(mints_map.len());
        for (mint, mut row) in mints_map {
            row.spot_price_usd = token_spot_hints.get(&mint).copied();
            row.liquidity_usd = token_liq_max.get(&mint).copied();
            let _ = update_mint_metadata(
                db,
                &row.mint_pubkey,
                row.decimals,
                row.symbol.as_deref(),
                row.name.as_deref(),
                row.category.as_deref(),
                row.image_url.as_deref(),
                row.coingecko_id.as_deref(),
                row.spot_price_usd,
                row.liquidity_usd,
                row.market_cap_usd,
                now_secs,
            )
            .await;
            mints_out.push(row);
        }

        // Cache metadata timestamp so enrich_mints_batch doesn't immediately refetch catalog tokens.
        {
            let mut cache = self.metadata_next_fetch.write().await;
            for row in &mints_out {
                cache.insert(row.mint_pubkey.clone(), now_secs + 300);
            }
        }

        info!(
            pools = pools_out.len(),
            tokens = mints_out.len(),
            categories_loaded = category_by_cg_id.len(),
            "Synced CoinGecko Solana DEX catalog"
        );

        (pools_out, mints_out)
    }

    /// Price a swap once using an explicit quote-side priority (`USDC > USDT > SOL`) and timestamped quote history.
    pub async fn price_swap(&self, input: SwapPricingInput<'_>) -> PricedSwapInfo {
        let SwapPricingInput {
            mint_in,
            raw_amount_in,
            decimals_in,
            mint_out,
            raw_amount_out,
            decimals_out,
            block_time,
        } = input;
        let in_rank = quote_priority_rank(mint_in);
        let out_rank = quote_priority_rank(mint_out);

        let chosen = match (in_rank, out_rank) {
            (Some(ri), Some(ro)) => {
                if ri <= ro {
                    Some((mint_in, raw_amount_in, decimals_in))
                } else {
                    Some((mint_out, raw_amount_out, decimals_out))
                }
            }
            (Some(_), None) => Some((mint_in, raw_amount_in, decimals_in)),
            (None, Some(_)) => Some((mint_out, raw_amount_out, decimals_out)),
            (None, None) => None,
        };

        let Some((q_mint, q_raw, q_dec)) = chosen else {
            return PricedSwapInfo {
                quote_mint: None,
                usd_amount: None,
                quote_price_usd: None,
                quote_source: None,
                quote_age_secs: None,
                is_priced: false,
            };
        };

        let quote_qty = (q_raw as f64) / 10_f64.powi(i32::from(q_dec));
        let guard = self.quote_series.read().await;
        if let Some(series) = guard.get(q_mint) {
            // Prefer last valid observation at or before block_time within freshness; else nearest after within freshness.
            let before = series.range(..=block_time).next_back();
            let after = series.range(block_time..).next();

            let best = match (before, after) {
                (Some((ts_b, val_b)), Some((ts_a, val_a))) => {
                    let age_b = (block_time - *ts_b).abs();
                    let age_a = (*ts_a - block_time).abs();
                    if age_b <= self.quote_freshness_secs {
                        Some((*ts_b, val_b, age_b))
                    } else if age_a <= self.quote_freshness_secs {
                        Some((*ts_a, val_a, age_a))
                    } else {
                        None
                    }
                }
                (Some((ts_b, val_b)), None) => {
                    let age_b = (block_time - *ts_b).abs();
                    if age_b <= self.quote_freshness_secs {
                        Some((*ts_b, val_b, age_b))
                    } else {
                        None
                    }
                }
                (None, Some((ts_a, val_a))) => {
                    let age_a = (*ts_a - block_time).abs();
                    if age_a <= self.quote_freshness_secs {
                        Some((*ts_a, val_a, age_a))
                    } else {
                        None
                    }
                }
                (None, None) => None,
            };

            if let Some((_, (price, source), age)) = best {
                return PricedSwapInfo {
                    quote_mint: Some(q_mint.to_string()),
                    usd_amount: Some(quote_qty * *price),
                    quote_price_usd: Some(*price),
                    quote_source: Some(source.clone()),
                    quote_age_secs: Some(age),
                    is_priced: true,
                };
            }
        }

        PricedSwapInfo {
            quote_mint: Some(q_mint.to_string()),
            usd_amount: None,
            quote_price_usd: None,
            quote_source: None,
            quote_age_secs: None,
            is_priced: false,
        }
    }
}
