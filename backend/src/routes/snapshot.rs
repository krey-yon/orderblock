use crate::analytics::{RankingMode, SnapshotPayload, TimeWindow};
use crate::state::AppState;
use crate::venues::{Market, TRADING_PROGRAMS, TradingProgram};
use axum::Json;
use axum::extract::{Query, State};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct RestSnapshotQuery {
    #[serde(default)]
    pub market: Market,
    pub window: Option<TimeWindow>,
    pub ranking: Option<RankingMode>,
    pub search: Option<String>,
}

pub async fn get_markets() -> Json<&'static [TradingProgram]> {
    Json(TRADING_PROGRAMS)
}

pub async fn get_rest_snapshot(
    State(state): State<AppState>,
    Query(query): Query<RestSnapshotQuery>,
) -> Json<SnapshotPayload> {
    Json(
        state
            .analytics
            .snapshot(
                query.market,
                query.window.unwrap_or(TimeWindow::H1),
                query.ranking.unwrap_or(RankingMode::Gainers),
                "rest",
                query.search.as_deref(),
            )
            .await,
    )
}
