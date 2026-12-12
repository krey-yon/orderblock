use super::PricingEngine;
use crate::db::{PoolRow, upsert_pool};
use crate::decoder::dlmm::DecodedLbPair;
use crate::venues::{WHIRLPOOL, WHIRLPOOL_IMMUTABLE, trading_program};
use serde::Deserialize;
use sqlx::SqlitePool;
use tracing::debug;

#[derive(Deserialize)]
struct Catalog {
    data: Vec<CatalogPool>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CatalogPool {
    address: String,
    whirlpools_config: String,
    token_mint_a: String,
    token_mint_b: String,
    token_vault_a: String,
    token_vault_b: String,
    tvl_usdc: Option<String>,
}

impl PricingEngine {
    pub(crate) async fn sync_orca_catalog(&self, db: &SqlitePool) -> Vec<PoolRow> {
        let catalog = async {
            self.http
                .get("https://api.orca.so/v2/solana/pools")
                .query(&[("size", "100")])
                .send()
                .await?
                .error_for_status()?
                .json::<Catalog>()
                .await
        }
        .await;
        let catalog = match catalog {
            Ok(catalog) => catalog,
            Err(error) => {
                debug!(%error, "Orca catalog refresh unavailable");
                return Vec::new();
            }
        };

        let now = chrono::Utc::now().timestamp();
        let mut pools = Vec::new();
        for pool in catalog.data {
            // The Orca API exposes the config address; use its official program mapping.
            let owner = match pool.whirlpools_config.as_str() {
                "2LecshUwdy9xi7meFgHtFJQNSKk4KdTrcpvaB56dP2NQ" => WHIRLPOOL,
                "8pm8erUsaMpmZ47LttHAPgnDx7xGZUvxY4q47vTCs5Nj" => WHIRLPOOL_IMMUTABLE,
                _ => continue,
            };
            let program = trading_program(owner).unwrap();
            let Some(liquidity) = pool
                .tvl_usdc
                .as_deref()
                .and_then(|value| value.parse::<f64>().ok())
                .filter(|value| value.is_finite() && *value >= 0.0)
            else {
                continue;
            };
            let decoded = DecodedLbPair {
                token_x_mint: pool.token_mint_a,
                token_y_mint: pool.token_mint_b,
                reserve_x: pool.token_vault_a,
                reserve_y: pool.token_vault_b,
                bin_step: 0,
                active_id: 0,
                pair_type: 0,
                token_x_program_flag: 0,
                token_y_program_flag: 0,
            };
            if upsert_pool(
                db,
                &pool.address,
                program.id,
                &decoded,
                Some(liquidity),
                "orca_catalog",
                now,
            )
            .await
            .is_ok()
            {
                pools.push(PoolRow {
                    pool_pubkey: pool.address,
                    venue: program.id.into(),
                    token_x_mint: decoded.token_x_mint,
                    token_y_mint: decoded.token_y_mint,
                    reserve_x: decoded.reserve_x,
                    reserve_y: decoded.reserve_y,
                    bin_step: 0,
                    active_id: 0,
                    pair_type: 0,
                    token_x_program_flag: 0,
                    token_y_program_flag: 0,
                    liquidity_usd: Some(liquidity),
                    source: "orca_catalog".into(),
                    updated_at: now,
                });
            }
        }
        pools
    }
}
