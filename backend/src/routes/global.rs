use crate::state::AppState;
use axum::{Json, extract::State, http::StatusCode};
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::LazyLock,
    time::{Duration, Instant},
};
use tokio::sync::Mutex as AsyncMutex;

const CACHE_TTL: Duration = Duration::from_secs(10 * 60);
const STALE_TTL: Duration = Duration::from_secs(60 * 60);
const FAILURE_COOLDOWN: Duration = Duration::from_secs(60);

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct GlobalResponse {
    pub coins: u64,
    pub exchanges: u64,
    pub market_cap_usd: f64,
    pub change_24h: f64,
    pub volume_24h_usd: f64,
    pub btc_dominance: f64,
    pub eth_dominance: f64,
    pub updated_at: i64,
    pub fear_greed: Option<FearGreed>,
}

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FearGreed {
    pub value: u8,
    pub sentiment: String,
}

struct CacheEntry {
    response: Option<GlobalResponse>,
    fetched_at: Option<Instant>,
    failed_at: Option<Instant>,
}

static CACHE: LazyLock<AsyncMutex<HashMap<String, CacheEntry>>> =
    LazyLock::new(|| AsyncMutex::new(HashMap::new()));

pub async fn get_global(State(state): State<AppState>) -> Result<Json<GlobalResponse>, StatusCode> {
    let endpoint = format!(
        "{}/global",
        state.config.coingecko_base_url.trim_end_matches('/')
    );
    let header_name = state.config.coingecko_plan.header_name();
    let cache_key = format!("{endpoint}|{header_name}");
    // Hold this lock through refresh so concurrent requests share the same upstream call.
    let mut cache = CACHE.lock().await;
    let now = Instant::now();
    if let Some(entry) = cache.get(&cache_key) {
        if let (Some(response), Some(fetched_at)) = (&entry.response, entry.fetched_at)
            && now.duration_since(fetched_at) < CACHE_TTL
        {
            return Ok(Json(response.clone()));
        }
        if entry
            .failed_at
            .is_some_and(|failed_at| now.duration_since(failed_at) < FAILURE_COOLDOWN)
        {
            if let (Some(response), Some(fetched_at)) = (&entry.response, entry.fetched_at)
                && now.duration_since(fetched_at) < STALE_TTL
            {
                return Ok(Json(response.clone()));
            }
            return Err(StatusCode::BAD_GATEWAY);
        }
    }

    let request = reqwest::Client::new()
        .get(&endpoint)
        .timeout(Duration::from_secs(6));
    let request = match state.config.coingecko_api_key.as_deref() {
        Some(key) if !key.is_empty() => request.header(header_name, key),
        _ => request,
    };

    let fetched = async {
        let response = request.send().await.map_err(|_| ())?;
        if !response.status().is_success() {
            return Err(());
        }
        let payload = response.json::<Value>().await.map_err(|_| ())?;
        parse_global(&payload).ok_or(())
    }
    .await;

    match fetched {
        Ok(response) => {
            cache.insert(
                cache_key,
                CacheEntry {
                    response: Some(response.clone()),
                    fetched_at: Some(Instant::now()),
                    failed_at: None,
                },
            );
            Ok(Json(response))
        }
        Err(()) => {
            let entry = cache.entry(cache_key).or_insert(CacheEntry {
                response: None,
                fetched_at: None,
                failed_at: None,
            });
            entry.failed_at = Some(Instant::now());
            if let (Some(response), Some(fetched_at)) = (&entry.response, entry.fetched_at)
                && fetched_at.elapsed() < STALE_TTL
            {
                return Ok(Json(response.clone()));
            }
            Err(StatusCode::BAD_GATEWAY)
        }
    }
}

fn parse_global(payload: &Value) -> Option<GlobalResponse> {
    let data = payload.get("data")?;
    let coins = count(data.get("active_cryptocurrencies")?)?;
    let exchanges = count(data.get("markets")?)?;
    let market_cap_usd = nonnegative(data.get("total_market_cap")?.get("usd")?)?;
    let change_24h = number(data.get("market_cap_change_percentage_24h_usd")?)?;
    let volume_24h_usd = nonnegative(data.get("total_volume")?.get("usd")?)?;
    let btc_dominance = percentage(data.get("market_cap_percentage")?.get("btc")?)?;
    let eth_dominance = percentage(data.get("market_cap_percentage")?.get("eth")?)?;
    let fear_greed = data.get("fear_and_greed_index").and_then(parse_fear_greed);

    Some(GlobalResponse {
        coins,
        exchanges,
        market_cap_usd,
        change_24h,
        volume_24h_usd,
        btc_dominance,
        eth_dominance,
        updated_at: data.get("updated_at")?.as_i64().filter(|time| *time > 0)?,
        fear_greed,
    })
}

fn number(value: &Value) -> Option<f64> {
    let number = value.as_f64()?;
    number.is_finite().then_some(number)
}

fn nonnegative(value: &Value) -> Option<f64> {
    let number = number(value)?;
    (number >= 0.0).then_some(number)
}

fn percentage(value: &Value) -> Option<f64> {
    let number = nonnegative(value)?;
    (number <= 100.0).then_some(number)
}

fn count(value: &Value) -> Option<u64> {
    let count = nonnegative(value)?;
    (count.fract() == 0.0 && count <= u64::MAX as f64).then_some(count as u64)
}

fn parse_fear_greed(value: &Value) -> Option<FearGreed> {
    let index = value.get("value").and_then(number)?;
    if !(0.0..=100.0).contains(&index) || index.fract() != 0.0 {
        return None;
    }
    let sentiment = value.get("sentiment")?.as_str()?.to_ascii_lowercase();
    if !matches!(
        sentiment.as_str(),
        "extreme_fear" | "fear" | "neutral" | "greed" | "extreme_greed"
    ) {
        return None;
    }
    Some(FearGreed {
        value: index as u8,
        sentiment,
    })
}

#[cfg(test)]
mod tests {
    use super::{FearGreed, parse_global};
    use serde_json::json;

    fn fixture() -> serde_json::Value {
        json!({
            "data": {
                "active_cryptocurrencies": 20884,
                "markets": 1527,
                "updated_at": 1797175185,
                "total_market_cap": {"usd": 1824000000000.0},
                "market_cap_change_percentage_24h_usd": -0.6,
                "total_volume": {"usd": 36563000000.0},
                "market_cap_percentage": {"btc": 53.4, "eth": 9.97},
                "fear_and_greed_index": {"value": 12, "sentiment": "extreme_fear"}
            }
        })
    }

    #[test]
    fn parses_global_stats_and_fear_greed_fixture() {
        let parsed = parse_global(&fixture()).expect("valid global fixture");
        assert_eq!(parsed.coins, 20884);
        assert_eq!(parsed.updated_at, 1797175185);
        assert_eq!(parsed.exchanges, 1527);
        assert_eq!(parsed.market_cap_usd, 1_824_000_000_000.0);
        assert_eq!(parsed.change_24h, -0.6);
        assert_eq!(parsed.volume_24h_usd, 36_563_000_000.0);
        assert_eq!(parsed.btc_dominance, 53.4);
        assert_eq!(parsed.eth_dominance, 9.97);
        assert_eq!(
            parsed.fear_greed,
            Some(FearGreed {
                value: 12,
                sentiment: "extreme_fear".into(),
            })
        );
    }

    #[test]
    fn rejects_invalid_required_values_but_omits_invalid_fear_greed() {
        let mut invalid_required = fixture();
        invalid_required["data"]["market_cap_percentage"]["btc"] = json!(101.0);
        assert!(parse_global(&invalid_required).is_none());

        let mut invalid_optional = fixture();
        invalid_optional["data"]["fear_and_greed_index"]["value"] = json!(101);
        let parsed = parse_global(&invalid_optional).expect("valid stats");
        assert_eq!(parsed.fear_greed, None);
    }

    #[test]
    fn rejects_missing_fields_and_non_finite_numbers() {
        assert!(parse_global(&json!({"data": {}})).is_none());
        let mut invalid = fixture();
        invalid["data"]["total_volume"]["usd"] = json!("NaN");
        assert!(parse_global(&invalid).is_none());
    }
}
