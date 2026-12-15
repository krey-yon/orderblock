use axum::body::Body;
use axum::extract::FromRequestParts;
use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Request, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use futures_util::{SinkExt, StreamExt};
use std::time::Duration;
use tokio_tungstenite::tungstenite::Message as UpstreamMsg;

#[derive(Clone)]
pub struct ProxyConfig {
    pub client: reqwest::Client,
    pub upstream_base: String,
    pub upstream_ws_base: String,
}

impl ProxyConfig {
    pub fn new(upstream: &str) -> Self {
        Self::with_timeout(upstream, Duration::from_secs(30))
    }

    pub fn with_timeout(upstream: &str, timeout: Duration) -> Self {
        let base = upstream.trim_end_matches('/').to_string();
        let ws_base = if let Some(rest) = base.strip_prefix("https://") {
            format!("wss://{rest}")
        } else if let Some(rest) = base.strip_prefix("http://") {
            format!("ws://{rest}")
        } else {
            format!("ws://{base}")
        };
        Self {
            client: reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(5))
                .timeout(timeout)
                .redirect(reqwest::redirect::Policy::none())
                .build()
                .expect("proxy reqwest client"),
            upstream_base: base,
            upstream_ws_base: ws_base,
        }
    }
}

pub async fn proxy_fallback(State(proxy): State<ProxyConfig>, req: Request) -> Response {
    let is_ws_upgrade = req
        .headers()
        .get(axum::http::header::UPGRADE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.eq_ignore_ascii_case("websocket"));

    if is_ws_upgrade {
        let (mut parts, _body) = req.into_parts();
        let path_and_query = parts
            .uri
            .path_and_query()
            .map(|pq| pq.as_str())
            .unwrap_or("/")
            .to_string();

        if let Ok(upgrade) = WebSocketUpgrade::from_request_parts(&mut parts, &()).await {
            let target_ws = format!("{}{}", proxy.upstream_ws_base, path_and_query);
            return upgrade
                .on_upgrade(move |client_ws| forward_ws(client_ws, target_ws))
                .into_response();
        }
        return StatusCode::BAD_REQUEST.into_response();
    }

    let path_and_query = req
        .uri()
        .path_and_query()
        .map(|pq| pq.as_str())
        .unwrap_or("/")
        .to_string();
    let target_url = format!("{}{}", proxy.upstream_base, path_and_query);
    let method = req.method().clone();
    let req_headers = req.headers().clone();

    let body_bytes = match axum::body::to_bytes(req.into_body(), 16 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => return StatusCode::BAD_REQUEST.into_response(),
    };

    let mut builder = proxy.client.request(method, &target_url).body(body_bytes);
    for (k, v) in &req_headers {
        let lower = k.as_str().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "host"
                | "connection"
                | "keep-alive"
                | "transfer-encoding"
                | "upgrade"
                | "accept-encoding"
        ) {
            continue;
        }
        builder = builder.header(k, v);
    }

    let upstream_resp = match builder.send().await {
        Ok(resp) => resp,
        Err(err) if err.is_timeout() => {
            return (StatusCode::GATEWAY_TIMEOUT, "Frontend upstream timed out").into_response();
        }
        Err(_) => {
            return (
                StatusCode::BAD_GATEWAY,
                "Frontend upstream is starting or unavailable",
            )
                .into_response();
        }
    };

    let status = upstream_resp.status();
    let mut out_headers = HeaderMap::new();
    for (k, v) in upstream_resp.headers() {
        let lower = k.as_str().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "connection"
                | "keep-alive"
                | "proxy-authenticate"
                | "proxy-authorization"
                | "te"
                | "trailer"
                | "transfer-encoding"
                | "upgrade"
                | "content-length"
                | "content-encoding"
        ) {
            continue;
        }
        if let (Ok(name), Ok(val)) = (
            HeaderName::from_bytes(k.as_str().as_bytes()),
            HeaderValue::from_bytes(v.as_bytes()),
        ) {
            out_headers.append(name, val);
        }
    }

    let bytes = upstream_resp.bytes().await.unwrap_or_default();
    let mut resp = Response::new(Body::from(bytes));
    *resp.status_mut() = status;
    *resp.headers_mut() = out_headers;
    resp
}

async fn forward_ws(client_ws: WebSocket, target_ws: String) {
    let Ok((upstream_ws, _)) = tokio_tungstenite::connect_async(&target_ws).await else {
        return;
    };
    let (mut c_tx, mut c_rx) = client_ws.split();
    let (mut u_tx, mut u_rx) = upstream_ws.split();

    let c_to_u = async {
        while let Some(Ok(msg)) = c_rx.next().await {
            let mapped = match msg {
                Message::Text(t) => UpstreamMsg::Text(t.to_string().into()),
                Message::Binary(b) => UpstreamMsg::Binary(b),
                Message::Ping(p) => UpstreamMsg::Ping(p),
                Message::Pong(p) => UpstreamMsg::Pong(p),
                Message::Close(_) => break,
            };
            if u_tx.send(mapped).await.is_err() {
                break;
            }
        }
    };

    let u_to_c = async {
        while let Some(Ok(msg)) = u_rx.next().await {
            let mapped = match msg {
                UpstreamMsg::Text(t) => Message::Text(t.to_string().into()),
                UpstreamMsg::Binary(b) => Message::Binary(b),
                UpstreamMsg::Ping(p) => Message::Ping(p),
                UpstreamMsg::Pong(p) => Message::Pong(p),
                UpstreamMsg::Close(_) => break,
                _ => continue,
            };
            if c_tx.send(mapped).await.is_err() {
                break;
            }
        }
    };

    tokio::select! {
        _ = c_to_u => {},
        _ = u_to_c => {},
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::routing::{any, get};
    use tower::ServiceExt;

    #[tokio::test]
    async fn returns_504_when_upstream_exceeds_proxy_timeout() {
        let upstream_app = Router::new().route(
            "/slow",
            get(|| async {
                tokio::time::sleep(Duration::from_millis(300)).await;
                "too late"
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind slow upstream");
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let _ = axum::serve(listener, upstream_app).await;
        });

        let proxy = ProxyConfig::with_timeout(&format!("http://{addr}"), Duration::from_millis(50));
        let app = Router::new().fallback(any(proxy_fallback).with_state(proxy));
        let res = app
            .oneshot(Request::builder().uri("/slow").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(res.status(), StatusCode::GATEWAY_TIMEOUT);
    }
}
