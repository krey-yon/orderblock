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
        #[serde(default, rename = "compactDeltas")]
        compact_deltas: bool,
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
    #[serde(rename = "coverageStart", skip_serializing_if = "Option::is_none")]
    pub coverage_start: Option<Option<i64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub completeness: Option<CompletenessStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub telemetry: Option<IngestTelemetry>,
    #[serde(rename = "pricedFraction", skip_serializing_if = "Option::is_none")]
    pub priced_fraction: Option<f64>,
    #[serde(rename = "venueVolumeUsd", skip_serializing_if = "Option::is_none")]
    pub venue_volume_usd: Option<f64>,
    #[serde(rename = "venueBuyShare", skip_serializing_if = "Option::is_none")]
    pub venue_buy_share: Option<Option<f64>>,
    #[serde(rename = "totalExecutions", skip_serializing_if = "Option::is_none")]
    pub total_executions: Option<usize>,
    #[serde(rename = "uniqueSignatures", skip_serializing_if = "Option::is_none")]
    pub unique_signatures: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub breadth: Option<BreadthInfo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub groups: Option<Vec<GroupMetric>>,
    #[serde(rename = "pulsePoints", skip_serializing_if = "Option::is_none")]
    pub pulse_points: Option<Vec<Option<f64>>>,
    pub upserts: Vec<TokenRow>,
    pub removals: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cards: Option<Vec<TokenRow>>,
    #[serde(rename = "searchUniverse", skip_serializing_if = "Option::is_none")]
    pub search_universe: Option<Vec<TokenRow>>,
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

struct SnapshotMeta {
    coverage_start: Option<i64>,
    completeness: CompletenessStatus,
    telemetry: IngestTelemetry,
    priced_fraction: f64,
    venue_volume_usd: f64,
    venue_buy_share: Option<f64>,
    total_executions: usize,
    unique_signatures: usize,
    breadth: BreadthInfo,
    groups: Vec<GroupMetric>,
    pulse_points: Vec<Option<f64>>,
    cards: Vec<TokenRow>,
    search_universe: Vec<TokenRow>,
}

impl SnapshotMeta {
    fn from_payload(snap: &SnapshotPayload) -> Self {
        Self {
            coverage_start: snap.coverage_start,
            completeness: snap.completeness,
            telemetry: snap.telemetry.clone(),
            priced_fraction: snap.priced_fraction,
            venue_volume_usd: snap.venue_volume_usd,
            venue_buy_share: snap.venue_buy_share,
            total_executions: snap.total_executions,
            unique_signatures: snap.unique_signatures,
            breadth: snap.breadth.clone(),
            groups: snap.groups.clone(),
            pulse_points: snap.pulse_points.clone(),
            cards: snap.cards.clone(),
            search_universe: snap.search_universe.clone(),
        }
    }
}

struct ActiveSub {
    subscription_id: String,
    market: Market,
    window: TimeWindow,
    ranking: RankingMode,
    search: Option<String>,
    compact_deltas: bool,
    last_seq: u64,
    last_trade_seq: u64,
    last_rows: HashMap<String, TokenRow>,
    last_meta: SnapshotMeta,
}

fn changed_field<T: PartialEq>(compact: bool, previous: &T, next: T) -> Option<T> {
    if compact && previous == &next {
        None
    } else {
        Some(next)
    }
}

fn validate_str(s: &str, max_len: usize) -> bool {
    !s.is_empty() && s.len() <= max_len
}

async fn handle_ws(socket: WebSocket, state: AppState) {
    let (mut ws_tx, mut ws_rx) = socket.split();
    // Bounded per-connection outbound queue (backpressure protection).
    let (out_tx, mut out_rx) = mpsc::channel::<ServerWsMessage>(128);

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
    let mut dirty_trades = false;
    let mut dirty_delta = false;

    // Stream live trade bursts frequently while throttling heavy snapshot diffs independently.
    let batch_interval_ms = std::env::var("WS_BATCH_INTERVAL_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(50)
        .max(10);
    let delta_interval_ms = std::env::var("WS_DELTA_INTERVAL_MS")
        .ok()
        .and_then(|value| value.parse::<u64>().ok())
        .unwrap_or(250)
        .max(50);
    let mut trade_tick = tokio::time::interval(Duration::from_millis(batch_interval_ms));
    trade_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut delta_tick = tokio::time::interval(Duration::from_millis(delta_interval_ms));
    delta_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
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
                            Ok(ClientWsMessage::Subscribe { request_id, market, window, ranking, mint, search, compact_deltas }) => {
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

                                let last_meta = SnapshotMeta::from_payload(&snap);
                                active = Some(ActiveSub {
                                    subscription_id: sub_id.clone(),
                                    market,
                                    window,
                                    ranking,
                                    search,
                                    compact_deltas,
                                    last_seq: seq,
                                    last_trade_seq: seq,
                                    last_rows,
                                    last_meta,
                                });
                                dirty_trades = false;
                                dirty_delta = false;

                                if out_tx.try_send(ServerWsMessage::Snapshot {
                                    request_id: request_id.clone(),
                                    payload: Box::new(snap),
                                }).is_err() {
                                    break;
                                }

                                if let Some(inspect_mint) = mint.filter(|m| validate_str(m, 64)) {
                                    let state = state.clone();
                                    let out_tx = out_tx.clone();
                                    tokio::spawn(async move {
                                        let detail = state
                                            .analytics
                                            .token_detail(market, inspect_mint, window)
                                            .await;
                                        let _ = out_tx
                                            .send(ServerWsMessage::Detail {
                                                request_id,
                                                subscription_id: sub_id,
                                                detail: Box::new(detail),
                                            })
                                            .await;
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
                                let state = state.clone();
                                let out_tx = out_tx.clone();
                                tokio::spawn(async move {
                                    let detail = state.analytics.token_detail(market, mint, win).await;
                                    let _ = out_tx
                                        .send(ServerWsMessage::Detail {
                                            request_id,
                                            subscription_id: sub_id,
                                            detail: Box::new(detail),
                                        })
                                        .await;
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
                        dirty_trades = true;
                        dirty_delta = true;
                    }
                    Err(RecvError::Lagged(_)) => {
                        if let Some(ref sub) = active {
                            let _ = out_tx.try_send(ServerWsMessage::ResyncRequired {
                                subscription_id: sub.subscription_id.clone(),
                                reason: "broadcast_lagged",
                            });
                            dirty_trades = true;
                            dirty_delta = true;
                        }
                    }
                    Err(RecvError::Closed) => break,
                }
            }
            _ = trade_tick.tick() => {
                if !dirty_trades {
                    continue;
                }
                dirty_trades = false;
                let Some(ref mut sub) = active else {
                    continue;
                };

                let (current_seq, trades_opt) = {
                    let guard = state.analytics.read().await;
                    let current_seq = guard.seq;
                    let trades = guard.trades_between(sub.market, sub.last_trade_seq, current_seq);
                    (current_seq, trades)
                };
                let Some(new_trades) = trades_opt else {
                    let _ = out_tx.try_send(ServerWsMessage::ResyncRequired {
                        subscription_id: sub.subscription_id.clone(),
                        reason: "tape_buffer_overflow",
                    });
                    continue;
                };
                sub.last_trade_seq = current_seq;
                if !new_trades.is_empty() && out_tx.try_send(ServerWsMessage::Trades {
                    subscription_id: sub.subscription_id.clone(),
                    seq: current_seq,
                    trades: new_trades,
                }).is_err() {
                    break;
                }
            }
            _ = delta_tick.tick() => {
                if !dirty_delta {
                    continue;
                }
                dirty_delta = false;
                let Some(ref mut sub) = active else {
                    continue;
                };

                let snap = state.analytics
                    .snapshot(sub.market, sub.window, sub.ranking, &sub.subscription_id, sub.search.as_deref())
                    .await;
                if snap.seq == sub.last_seq {
                    // The shared snapshot cache is stale-while-revalidate; keep the
                    // delta dirty so the refreshed snapshot is delivered promptly.
                    dirty_delta = true;
                    continue;
                }
                let prev_seq = sub.last_seq;
                let snap_seq = snap.seq;
                let as_of = snap.as_of;
                let SnapshotPayload {
                    coverage_start,
                    completeness,
                    telemetry,
                    priced_fraction,
                    venue_volume_usd,
                    venue_buy_share,
                    total_executions,
                    unique_signatures,
                    breadth,
                    groups,
                    pulse_points,
                    rows,
                    cards,
                    search_universe,
                    ..
                } = snap;
                let compact = sub.compact_deltas;

                let mut upserts = Vec::new();
                let mut new_rows = HashMap::with_capacity(rows.len());
                let mut old_rows = std::mem::take(&mut sub.last_rows);
                for row in rows {
                    if let Some(prev) = old_rows.remove(&row.mint)
                        && prev == row
                    {
                        new_rows.insert(row.mint.clone(), prev);
                        continue;
                    }
                    new_rows.insert(row.mint.clone(), row.clone());
                    upserts.push(row);
                }
                let removals: Vec<String> = old_rows.into_keys().collect();

                let before = &sub.last_meta;
                let telemetry_delta = if compact && before.telemetry == telemetry {
                    None
                } else {
                    Some(telemetry.clone())
                };
                let breadth_delta = if compact && before.breadth == breadth {
                    None
                } else {
                    Some(breadth.clone())
                };
                let groups_delta = if compact && before.groups == groups {
                    None
                } else {
                    Some(groups.clone())
                };
                let pulse_points_delta = if compact && before.pulse_points == pulse_points {
                    None
                } else {
                    Some(pulse_points.clone())
                };
                let cards_delta = if compact && before.cards == cards {
                    None
                } else {
                    Some(cards.clone())
                };
                let search_universe_delta = if compact && before.search_universe == search_universe {
                    None
                } else {
                    Some(search_universe.clone())
                };
                let delta = DeltaPayload {
                    subscription_id: sub.subscription_id.clone(),
                    prev_seq,
                    seq: snap_seq,
                    as_of,
                    coverage_start: changed_field(compact, &before.coverage_start, coverage_start),
                    completeness: changed_field(compact, &before.completeness, completeness),
                    telemetry: telemetry_delta,
                    priced_fraction: changed_field(compact, &before.priced_fraction, priced_fraction),
                    venue_volume_usd: changed_field(compact, &before.venue_volume_usd, venue_volume_usd),
                    venue_buy_share: changed_field(compact, &before.venue_buy_share, venue_buy_share),
                    total_executions: changed_field(compact, &before.total_executions, total_executions),
                    unique_signatures: changed_field(compact, &before.unique_signatures, unique_signatures),
                    breadth: breadth_delta,
                    groups: groups_delta,
                    pulse_points: pulse_points_delta,
                    upserts,
                    removals,
                    cards: cards_delta,
                    search_universe: search_universe_delta,
                };

                sub.last_seq = snap_seq;
                sub.last_rows = new_rows;
                sub.last_meta = SnapshotMeta {
                    coverage_start,
                    completeness,
                    telemetry,
                    priced_fraction,
                    venue_volume_usd,
                    venue_buy_share,
                    total_executions,
                    unique_signatures,
                    breadth,
                    groups,
                    pulse_points,
                    cards,
                    search_universe,
                };

                if out_tx.try_send(ServerWsMessage::Delta {
                    payload: Box::new(delta),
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
