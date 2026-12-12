use crate::analytics::{
    BreadthInfo, CompletenessStatus, GroupMetric, IngestTelemetry, RankingMode, SnapshotPayload,
    TimeWindow, TokenDetailPayload, TokenRow, TradeTapeItem,
};
use crate::state::AppState;
use crate::venues::Market;
use axum::extract::State;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::response::IntoResponse;
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::Duration;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::mpsc;

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientWsMessage {
    Subscribe {
        #[serde(rename = "requestId")]
        request_id: String,
        #[serde(default)]
        market: Market,
        window: TimeWindow,
        ranking: RankingMode,
        #[serde(default)]
        mint: Option<String>,
        #[serde(default)]
        search: Option<String>,
    },
    Inspect {
        #[serde(rename = "requestId")]
        request_id: String,
        mint: String,
        #[serde(default)]
        window: Option<TimeWindow>,
    },
    Ping {
        #[serde(rename = "requestId")]
        request_id: Option<String>,
    },
}

#[derive(Debug, Serialize)]
pub struct DeltaPayload {
    #[serde(rename = "subscriptionId")]
    pub subscription_id: String,
    #[serde(rename = "prevSeq")]
    pub prev_seq: u64,
    pub seq: u64,
    #[serde(rename = "asOf")]
    pub as_of: i64,
    #[serde(rename = "coverageStart")]
    pub coverage_start: Option<i64>,
    pub completeness: CompletenessStatus,
    pub telemetry: IngestTelemetry,
    #[serde(rename = "pricedFraction")]
    pub priced_fraction: f64,
    #[serde(rename = "venueVolumeUsd")]
    pub venue_volume_usd: f64,
    #[serde(rename = "venueBuyShare")]
    pub venue_buy_share: Option<f64>,
    #[serde(rename = "totalExecutions")]
    pub total_executions: usize,
    #[serde(rename = "uniqueSignatures")]
    pub unique_signatures: usize,
    pub breadth: BreadthInfo,
    pub groups: Vec<GroupMetric>,
    #[serde(rename = "pulsePoints")]
    pub pulse_points: Vec<Option<f64>>,
    pub upserts: Vec<TokenRow>,
    pub removals: Vec<String>,
    pub cards: Vec<TokenRow>,
    #[serde(rename = "searchUniverse")]
    pub search_universe: Vec<TokenRow>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ServerWsMessage {
    Snapshot {
        #[serde(rename = "requestId")]
        request_id: String,
        #[serde(flatten)]
        payload: Box<SnapshotPayload>,
    },
    Delta {
        #[serde(flatten)]
        payload: Box<DeltaPayload>,
    },
    Trades {
        #[serde(rename = "subscriptionId")]
        subscription_id: String,
        seq: u64,
        trades: Vec<TradeTapeItem>,
    },
    Detail {
        #[serde(rename = "requestId")]
        request_id: String,
        #[serde(rename = "subscriptionId")]
        subscription_id: String,
        detail: Box<TokenDetailPayload>,
    },
    Heartbeat {
        #[serde(rename = "asOf")]
        as_of: i64,
        seq: u64,
        #[serde(rename = "serverTime")]
        server_time: i64,
    },
    ResyncRequired {
        #[serde(rename = "subscriptionId")]
        subscription_id: String,
        reason: &'static str,
    },
    Error {
        #[serde(rename = "requestId")]
        request_id: Option<String>,
        message: String,
    },
}

pub async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws(socket, state))
}

struct ActiveSub {
    subscription_id: String,
    market: Market,
    window: TimeWindow,
    ranking: RankingMode,
    search: Option<String>,
    last_seq: u64,
    last_rows: HashMap<String, TokenRow>,
}

fn validate_str(s: &str, max_len: usize) -> bool {
    !s.is_empty() && s.len() <= max_len
}

async fn handle_ws(socket: WebSocket, state: AppState) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    // Bounded per-connection outbound queue (backpressure protection).
    let (out_tx, mut out_rx) = mpsc::channel::<ServerWsMessage>(64);

    let writer_task = tokio::spawn(async move {
        while let Some(msg) = out_rx.recv().await {
            if let Ok(json_str) = serde_json::to_string(&msg)
                && ws_tx.send(Message::Text(json_str.into())).await.is_err()
            {
                break;
            }
        }
    });

    let mut notify_rx = state.notify_tx.subscribe();
    let mut sub_counter = 0u64;
    let mut active: Option<ActiveSub> = None;
    let mut dirty = false;

    // Coalesce bursts of state notifications briefly, while keeping the live feed responsive.
    // The minimum avoids a busy loop if an invalid value is configured.
    let batch_interval_ms = std::env::var("WS_BATCH_INTERVAL_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(50)
        .max(10);
    let mut batch_tick = tokio::time::interval(Duration::from_millis(batch_interval_ms));
    let mut heartbeat_tick = tokio::time::interval(Duration::from_secs(15));

    loop {
        tokio::select! {
            inbound = ws_rx.next() => {
                let Some(Ok(frame)) = inbound else {
                    break;
                };
                match frame {
                    Message::Text(txt) => {
                        if txt.len() > 2048 {
                            let _ = out_tx.try_send(ServerWsMessage::Error {
                                request_id: None,
                                message: "payload too large".to_string(),
                            });
                            continue;
                        }
                        match serde_json::from_str::<ClientWsMessage>(&txt) {
                            Ok(ClientWsMessage::Subscribe { request_id, market, window, ranking, mint, search }) => {
                                if !validate_str(&request_id, 64) || search.as_deref().is_some_and(|s| s.len() > 64) {
                                    let _ = out_tx.try_send(ServerWsMessage::Error {
                                        request_id: Some(request_id),
                                        message: "invalid requestId or search length".to_string(),
                                    });
                                    continue;
                                }
                                sub_counter += 1;
                                let sub_id = format!("sub-{sub_counter}");
                                let snap = state.analytics
                                    .snapshot(market, window, ranking, &sub_id, search.as_deref())
                                    .await;

                                let last_rows = snap.rows.iter().map(|r| (r.mint.clone(), r.clone())).collect();
                                let seq = snap.seq;

                                active = Some(ActiveSub {
                                    subscription_id: sub_id.clone(),
                                    market,
                                    window,
                                    ranking,
                                    search,
                                    last_seq: seq,
                                    last_rows,
                                });
                                dirty = false;

                                if out_tx.try_send(ServerWsMessage::Snapshot {
                                    request_id: request_id.clone(),
                                    payload: Box::new(snap),
                                }).is_err() {
                                    break;
                                }

                                if let Some(inspect_mint) = mint.filter(|m| validate_str(m, 64)) {
                                    let detail = state.analytics.token_detail(market, inspect_mint, window).await;
                                    let _ = out_tx.try_send(ServerWsMessage::Detail {
                                        request_id,
                                        subscription_id: sub_id,
                                        detail: Box::new(detail),
                                    });
                                }
                            }
                            Ok(ClientWsMessage::Inspect { request_id, mint, window }) => {
                                if !validate_str(&request_id, 64) || !validate_str(&mint, 64) {
                                    let _ = out_tx.try_send(ServerWsMessage::Error {
                                        request_id: Some(request_id),
                                        message: "invalid mint or requestId".to_string(),
                                    });
                                    continue;
                                }
                                let win = window.or_else(|| active.as_ref().map(|a| a.window)).unwrap_or(TimeWindow::H1);
                                let sub_id = active.as_ref().map(|a| a.subscription_id.clone()).unwrap_or_else(|| "none".to_string());
                                let market = active.as_ref().map(|sub| sub.market).unwrap_or_default();
                                let detail = state.analytics.token_detail(market, mint, win).await;
                                let _ = out_tx.try_send(ServerWsMessage::Detail {
                                    request_id,
                                    subscription_id: sub_id,
                                    detail: Box::new(detail),
                                });
                            }
                            Ok(ClientWsMessage::Ping { .. }) => {
                                let (as_of, seq) = {
                                    let guard = state.analytics.read().await;
                                    (guard.as_of_watermark(), guard.seq)
                                };
                                let _ = out_tx.try_send(ServerWsMessage::Heartbeat {
                                    as_of,
                                    seq,
                                    server_time: chrono::Utc::now().timestamp(),
                                });
                            }
                            Err(err) => {
                                let _ = out_tx.try_send(ServerWsMessage::Error {
                                    request_id: None,
                                    message: format!("invalid message: {err}"),
                                });
                            }
                        }
                    }
                    Message::Close(_) => break,
                    _ => {}
                }
            }
            notif = notify_rx.recv() => {
                match notif {
                    Ok(()) => {
                        dirty = true;
                    }
                    Err(RecvError::Lagged(_)) => {
                        if let Some(ref sub) = active {
                            let _ = out_tx.try_send(ServerWsMessage::ResyncRequired {
                                subscription_id: sub.subscription_id.clone(),
                                reason: "broadcast_lagged",
                            });
                            dirty = true;
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            _ = batch_tick.tick() => {
                if !dirty {
                    continue;
                }
                dirty = false;
                let Some(ref mut sub) = active else {
                    continue;
                };

                let snap = state.analytics
                    .snapshot(sub.market, sub.window, sub.ranking, &sub.subscription_id, sub.search.as_deref())
                    .await;
                if snap.seq == sub.last_seq {
                    continue;
                }

                let mut upserts = Vec::new();
                let mut new_map = HashMap::with_capacity(snap.rows.len());
                for row in &snap.rows {
                    new_map.insert(row.mint.clone(), row.clone());
                    if sub.last_rows.get(&row.mint) != Some(row) {
                        upserts.push(row.clone());
                    }
                }
                let removals: Vec<String> = sub
                    .last_rows
                    .keys()
                    .filter(|m| !new_map.contains_key(*m))
                    .cloned()
                    .collect();

                let new_trades = state.analytics.read().await
                    .trades_between(sub.market, sub.last_seq, snap.seq);

                let prev_seq = sub.last_seq;
                sub.last_seq = snap.seq;
                sub.last_rows = new_map;

                let delta_res = out_tx.try_send(ServerWsMessage::Delta {
                    payload: Box::new(DeltaPayload {
                        subscription_id: sub.subscription_id.clone(),
                        prev_seq,
                        seq: snap.seq,
                        as_of: snap.as_of,
                        coverage_start: snap.coverage_start,
                        completeness: snap.completeness,
                        telemetry: snap.telemetry,
                        priced_fraction: snap.priced_fraction,
                        venue_volume_usd: snap.venue_volume_usd,
                        venue_buy_share: snap.venue_buy_share,
                        total_executions: snap.total_executions,
                        unique_signatures: snap.unique_signatures,
                        breadth: snap.breadth,
                        groups: snap.groups,
                        pulse_points: snap.pulse_points,
                        upserts,
                        removals,
                        cards: snap.cards,
                        search_universe: snap.search_universe,
                    }),
                });

                if delta_res.is_err() {
                    break;
                }

                if !new_trades.is_empty() && out_tx.try_send(ServerWsMessage::Trades {
                    subscription_id: sub.subscription_id.clone(),
                    seq: snap.seq,
                    trades: new_trades,
                }).is_err() {
                    break;
                }
            }
            _ = heartbeat_tick.tick() => {
                let (as_of, seq) = {
                    let guard = state.analytics.read().await;
                    (guard.as_of_watermark(), guard.seq)
                };
                let _ = out_tx.try_send(ServerWsMessage::Heartbeat {
                    as_of,
                    seq,
                    server_time: chrono::Utc::now().timestamp(),
                });
            }
        }
    }

    writer_task.abort();
}
