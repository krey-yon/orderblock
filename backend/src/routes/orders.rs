use axum::Json;
use axum::extract::{Path, Query, State};
use serde::{Deserialize, Serialize};
use crate::error::AppError;
use crate::state::{
    AppState, OrderDetailResponse, OrderRecord, OrderStatus, OrdersResponse, build_order_detail,
    compute_summary,
};

#[derive(Debug, Deserialize)]
pub struct ListOrdersQuery {
    pub limit: Option<usize>,
}

#[derive(Debug, Deserialize)]
pub struct PatchOrderQuery {
    pub fail: Option<u8>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateOrderStatusRequest {
    pub status: OrderStatus,
}

#[derive(Debug, Serialize)]
pub struct UpdateOrderStatusResponse {
    pub order: OrderRecord,
}

pub async fn list_orders(
    State(state): State<AppState>,
    Query(query): Query<ListOrdersQuery>,
) -> Json<OrdersResponse> {
    let guard = state.orders.read().await;
    let summary = compute_summary(&guard);
    let orders = match query.limit {
        Some(limit) => guard.iter().take(limit).cloned().collect(),
        None => guard.clone(),
    };

    Json(OrdersResponse {
        orders,
        summary,
        generated_at: "2026-12-04T14:00:00.000Z".to_string(),
    })
}

pub async fn get_order_detail(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<OrderDetailResponse>, AppError> {
    let guard = state.orders.read().await;
    let order = guard
        .iter()
        .find(|item| item.id == id)
        .ok_or_else(|| AppError::NotFound(format!("Order {id} not found")))?;

    Ok(Json(build_order_detail(order)))
}

pub async fn update_order_status(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Query(query): Query<PatchOrderQuery>,
    Json(payload): Json<UpdateOrderStatusRequest>,
) -> Result<Json<UpdateOrderStatusResponse>, AppError> {
    if query.fail == Some(1) {
        return Err(AppError::ServiceUnavailable(
            "Simulated execution venue rejection (rollback triggered)".to_string(),
        ));
    }

    let mut guard = state.orders.write().await;
    let order = guard
        .iter_mut()
        .find(|item| item.id == id)
        .ok_or_else(|| AppError::NotFound(format!("Order {id} not found")))?;

    order.status = payload.status;
    order.filled_size = match payload.status {
        OrderStatus::Filled => order.size,
        OrderStatus::Open => 0,
        OrderStatus::Partial => (order.size / 2).max(25),
        OrderStatus::Cancelled => order.filled_size,
    };

    Ok(Json(UpdateOrderStatusResponse {
        order: order.clone(),
    }))
}
