//! HTTP endpoints hosted directly by the Rust gateway:
//! - `POST /hooks/kofi`
//! - `POST /hooks/github-sponsors`
//! - `GET /public/support.json`
//! - `GET /maintenance`
//! - `POST /maintenance`
//! - `POST /maintenance/cancel`

use crate::App;
use axum::body::Bytes;
use axum::extract::{ConnectInfo, RawQuery, State};
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;

const MAX_WEBHOOK_BYTES: usize = 64 * 1024;

pub async fn kofi_hook(State(app): State<Arc<App>>, body: Bytes) -> Response {
    if body.len() > MAX_WEBHOOK_BYTES {
        return (StatusCode::PAYLOAD_TOO_LARGE, r#"{"error":"body too large"}"#).into_response();
    }
    let (code, payload) = app.sessions.handle_kofi_webhook(&body).await;
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, [(header::CONTENT_TYPE, "application/json")], payload.to_string()).into_response()
}

pub async fn github_sponsors_hook(State(app): State<Arc<App>>, headers: HeaderMap, body: Bytes) -> Response {
    if body.len() > MAX_WEBHOOK_BYTES {
        return (StatusCode::PAYLOAD_TOO_LARGE, r#"{"error":"body too large"}"#).into_response();
    }
    let event = headers.get("x-github-event").and_then(|v| v.to_str().ok()).unwrap_or("");
    let sig = headers.get("x-hub-signature-256").and_then(|v| v.to_str().ok());
    let (code, payload) = app.sessions.handle_github_sponsors_webhook(event, sig, &body).await;
    let status = StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    (status, [(header::CONTENT_TYPE, "application/json")], payload.to_string()).into_response()
}

pub async fn public_support(State(app): State<Arc<App>>) -> Response {
    let payload = app.sessions.public_support_json().await;
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "public, max-age=300"),
            (header::ACCESS_CONTROL_ALLOW_ORIGIN, "*"),
        ],
        payload.to_string(),
    )
        .into_response()
}

pub async fn maintenance_status(State(app): State<Arc<App>>) -> Response {
    let payload = app.sessions.maintenance_json();
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")],
        payload.to_string(),
    )
        .into_response()
}

fn json_response(status: StatusCode, payload: Value) -> Response {
    (status, [(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")], payload.to_string())
        .into_response()
}

pub(crate) fn bearer_matches_admin(app: &App, headers: &HeaderMap) -> bool {
    let admin_pw = app.sessions.config.admin_password.trim();
    if admin_pw.is_empty() {
        return false;
    }
    let Some(auth) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()) else {
        return false;
    };
    let Some((scheme, token)) = auth.trim().split_once(' ') else {
        return false;
    };
    scheme.eq_ignore_ascii_case("bearer")
        && playmat_platform::session::ct_eq(token.trim().as_bytes(), admin_pw.as_bytes())
}

fn is_direct_loopback(peer: Option<SocketAddr>, headers: &HeaderMap) -> bool {
    peer.is_some_and(|addr| addr.ip().is_loopback())
        && !headers.contains_key("x-forwarded-for")
        && !headers.contains_key("x-real-ip")
        && !headers.contains_key("forwarded")
}

/// Authorizes deploy/admin calls: direct loopback (matching `Health.java`) or `Bearer <admin_password>`.
pub(crate) fn authorize_maintenance(app: &App, peer: Option<SocketAddr>, headers: &HeaderMap) -> Option<&'static str> {
    if bearer_matches_admin(app, headers) {
        Some("admin")
    } else if is_direct_loopback(peer, headers) {
        Some("deploy")
    } else {
        None
    }
}

pub async fn maintenance_start(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    RawQuery(raw_query): RawQuery,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    let Some(actor) = authorize_maintenance(&app, Some(peer), &headers) else {
        return json_response(StatusCode::FORBIDDEN, json!({"error": "forbidden"}));
    };
    if body.len() > MAX_WEBHOOK_BYTES {
        return json_response(StatusCode::PAYLOAD_TOO_LARGE, json!({"error": "body too large"}));
    }

    let mut minutes: Option<i64> = None;
    let mut message: Option<String> = None;
    let mut restart_when_idle: Option<bool> = None;

    if !body.iter().all(|b| b.is_ascii_whitespace()) {
        let Ok(Value::Object(obj)) = serde_json::from_slice::<Value>(&body) else {
            return json_response(StatusCode::BAD_REQUEST, json!({"error": "body must be a JSON object"}));
        };
        if let Some(m) = obj.get("minutes") {
            let Some(n) = m.as_i64() else {
                return json_response(StatusCode::BAD_REQUEST, json!({"error": "minutes must be an integer"}));
            };
            minutes = Some(n);
        }
        if let Some(msg) = obj.get("message").or_else(|| obj.get("reason")) {
            let Some(s) = msg.as_str() else {
                return json_response(StatusCode::BAD_REQUEST, json!({"error": "message must be a string"}));
            };
            message = Some(s.to_string());
        }
        if let Some(restart) = obj.get("restartWhenIdle") {
            let Some(b) = restart.as_bool() else {
                return json_response(StatusCode::BAD_REQUEST, json!({"error": "restartWhenIdle must be a boolean"}));
            };
            restart_when_idle = Some(b);
        }
    }

    if let Some(q) = raw_query {
        for (k, v) in url::form_urlencoded::parse(q.as_bytes()) {
            match k.as_ref() {
                "minutes" => {
                    let Ok(n) = v.trim().parse::<i64>() else {
                        return json_response(
                            StatusCode::BAD_REQUEST,
                            json!({"error": "minutes is a whole number from 0 to 1440"}),
                        );
                    };
                    minutes = Some(n);
                }
                "message" | "reason" => {
                    message = Some(v.into_owned());
                }
                "restartWhenIdle" => {
                    let parsed = match v.trim().to_ascii_lowercase().as_str() {
                        "true" | "1" | "on" | "yes" => true,
                        "false" | "0" | "off" | "no" => false,
                        _ => {
                            return json_response(
                                StatusCode::BAD_REQUEST,
                                json!({"error": "restartWhenIdle must be true or false"}),
                            );
                        }
                    };
                    restart_when_idle = Some(parsed);
                }
                _ => {}
            }
        }
    }

    let minutes = minutes.unwrap_or(0);
    let message = message.unwrap_or_default();
    let restart_when_idle = restart_when_idle.unwrap_or(false);

    match app.sessions.start_maintenance(minutes, &message, restart_when_idle, actor).await {
        Ok(plan) => json_response(
            StatusCode::OK,
            json!({
                "ok": true,
                "active": true,
                "maintenanceAt": plan.starts_at,
                "startsAt": plan.starts_at,
                "message": plan.message,
                "restartWhenIdle": plan.restart_when_idle,
                "announcedBy": plan.announced_by,
                "announcedAt": plan.announced_at,
            }),
        ),
        Err(err) => json_response(StatusCode::BAD_REQUEST, json!({"error": err})),
    }
}

pub async fn maintenance_cancel(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    let Some(actor) = authorize_maintenance(&app, Some(peer), &headers) else {
        return json_response(StatusCode::FORBIDDEN, json!({"error": "forbidden"}));
    };
    let cancelled = app.sessions.cancel_maintenance(actor).await;
    json_response(StatusCode::OK, json!({"ok": true, "cancelled": cancelled}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::host::Hosts;
    use crate::metrics::Metrics;
    use playmat_platform::event::EventManager;
    use playmat_platform::lobby::{LobbyManager, MAIN_ROOM_ID};
    use playmat_platform::session::{ServerConfig, SessionManager};
    use playmat_platform::Platform;
    use playmat_protocol::handlers::Caller;
    use playmat_protocol::jsonrpc::{Outcome, Request};
    use playmat_protocol::routes::RouteTable;
    use std::sync::atomic::AtomicBool;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    async fn test_app(admin_password: &str) -> (Arc<App>, Arc<LobbyManager>) {
        let cfg = ServerConfig { admin_password: admin_password.into(), ..ServerConfig::default() };
        let sessions = SessionManager::in_memory(cfg).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let platform =
            Platform::with_services(None, None, None, events, Some(sessions.clone()), Some(lobby.clone()), None, None);
        let app = Arc::new(App {
            config: Config {
                listen: "127.0.0.1:0".parse().unwrap(),
                java_url: None,
                trusted_proxies: vec![],
                state_diffs: true,
                max_outgoing_bytes: 1024 * 1024,
                max_message_bytes: 1024 * 1024,
                routes: RouteTable::default(),
                shadow_users: None,
                rust_host: true,
                allowed_origins: vec![],
                strip_header_domain: false,
            },
            metrics: Metrics::default(),
            handlers: platform,
            sessions,
            lobby: Some(lobby.clone()),
            accounts: AtomicBool::new(false),
            hosts: Arc::new(Hosts::new(false)),
            totals: None,
        });
        (app, lobby)
    }

    async fn spawn_server(app: Arc<App>) -> (SocketAddr, tokio::task::JoinHandle<()>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let router = crate::build_router(app);
        let task = tokio::spawn(async move {
            axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>()).await.unwrap();
        });
        (addr, task)
    }

    async fn http_call(
        addr: SocketAddr,
        method: &str,
        path: &str,
        extra_headers: &[(&str, &str)],
        body: &str,
    ) -> (u16, Value) {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let mut req = format!(
            "{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\nContent-Length: {}\r\n",
            body.len()
        );
        if !body.is_empty() {
            req.push_str("Content-Type: application/json\r\n");
        }
        for (k, v) in extra_headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        req.push_str(body);
        stream.write_all(req.as_bytes()).await.unwrap();

        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let text = String::from_utf8(raw).unwrap();
        let (head, resp_body) = text.split_once("\r\n\r\n").unwrap();
        let status: u16 = head.lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
        let json: Value = serde_json::from_str(resp_body.trim()).unwrap();
        (status, json)
    }

    #[tokio::test]
    async fn healthz_and_maintenance_lifecycle() {
        let (app, lobby) = test_app("secret-admin").await;

        // Add one online user and one active game to verify /healthz counts
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        app.sessions.register_connection(1, "127.0.0.1", tx);
        let alice = Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 1, ..Caller::default() };
        app.sessions
            .call(
                &alice,
                &Request {
                    id: Some(json!(1)),
                    method: "connectUser".into(),
                    params: vec![json!("Alice"), json!(""), json!("s1")],
                },
            )
            .await;
        let Outcome::Result(tv) = lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(2)),
                    method: "roomCreateTable".into(),
                    params: vec![json!("s1"), json!(MAIN_ROOM_ID), json!({"name": "Health Table"})],
                },
            )
            .await
        else {
            panic!("expected table");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();
        for (name, pt) in [("Alice", "HUMAN"), ("Bot", "COMPUTER_MAD")] {
            lobby
                .call(
                    &alice,
                    &Request {
                        id: Some(json!(3)),
                        method: "roomJoinTable".into(),
                        params: vec![
                            json!("s1"),
                            json!(MAIN_ROOM_ID),
                            json!(tid),
                            json!(name),
                            json!(pt),
                            json!(6),
                            json!({}),
                        ],
                    },
                )
                .await;
        }
        lobby
            .call(
                &alice,
                &Request {
                    id: Some(json!(4)),
                    method: "matchStart".into(),
                    params: vec![json!("s1"), json!(MAIN_ROOM_ID), json!(tid)],
                },
            )
            .await;

        let (addr, server) = spawn_server(app.clone()).await;

        // Initial /healthz and GET /maintenance
        let (code, h0) = http_call(addr, "GET", "/healthz", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(h0["ok"], true);
        assert_eq!(h0["status"], "ok");
        assert_eq!(h0["gamesRunning"], 1);
        assert_eq!(h0["usersOnline"], 1);
        assert!(h0["maintenanceAt"].is_null());

        let (code, m0) = http_call(addr, "GET", "/maintenance", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(m0["active"], false);

        // POST /maintenance with query params from loopback
        let (code, started) =
            http_call(addr, "POST", "/maintenance?minutes=5&message=Updating%20to%20v2", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(started["ok"], true);
        assert_eq!(started["active"], true);
        let starts_at = started["maintenanceAt"].as_i64().unwrap();
        assert!(starts_at > 0);
        assert_eq!(started["message"], "Updating to v2");

        // /healthz and GET /maintenance reflect live maintenance state
        let (code, h1) = http_call(addr, "GET", "/healthz", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(h1["maintenanceAt"], starts_at);

        let (code, m1) = http_call(addr, "GET", "/maintenance", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(m1["active"], true);
        assert_eq!(m1["maintenanceAt"], starts_at);
        assert_eq!(m1["message"], "Updating to v2");

        // Invalid minutes rejected with 400
        let (code, _) = http_call(addr, "POST", "/maintenance?minutes=1441", &[], "").await;
        assert_eq!(code, 400);

        // Forwarded request without bearer token rejected with 403
        let (code, _) =
            http_call(addr, "POST", "/maintenance", &[("X-Forwarded-For", "203.0.113.10")], r#"{"minutes":1}"#).await;
        assert_eq!(code, 403);

        // Forwarded request WITH valid bearer admin token succeeds and updates reason
        let (code, json_started) = http_call(
            addr,
            "POST",
            "/maintenance",
            &[("X-Forwarded-For", "203.0.113.10"), ("Authorization", "Bearer secret-admin")],
            r#"{"minutes":10,"reason":"Planned reboot"}"#,
        )
        .await;
        assert_eq!(code, 200);
        assert_eq!(json_started["message"], "Planned reboot");

        // POST /maintenance/cancel clears maintenance
        let (code, c1) = http_call(addr, "POST", "/maintenance/cancel", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(c1["cancelled"], true);

        let (code, c2) = http_call(addr, "POST", "/maintenance/cancel", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(c2["cancelled"], false);

        let (code, h2) = http_call(addr, "GET", "/healthz", &[], "").await;
        assert_eq!(code, 200);
        assert!(h2["maintenanceAt"].is_null());

        let (code, m2) = http_call(addr, "GET", "/maintenance", &[], "").await;
        assert_eq!(code, 200);
        assert_eq!(m2["active"], false);

        // Non-loopback peer gating unit check
        let remote: SocketAddr = "203.0.113.5:5555".parse().unwrap();
        assert!(authorize_maintenance(&app, Some(remote), &HeaderMap::new()).is_none());
        let mut bearer_headers = HeaderMap::new();
        bearer_headers.insert(header::AUTHORIZATION, "Bearer secret-admin".parse().unwrap());
        assert_eq!(authorize_maintenance(&app, Some(remote), &bearer_headers), Some("admin"));

        // GET /metrics and GET /totals enforce direct loopback or admin bearer auth
        let (code, _) = http_call_raw(addr, "GET", "/metrics", &[]).await;
        assert_eq!(code, 200);
        let (code, _) = http_call_raw(addr, "GET", "/metrics", &[("X-Forwarded-For", "203.0.113.10")]).await;
        assert_eq!(code, 403);
        let (code, _) = http_call_raw(
            addr,
            "GET",
            "/metrics",
            &[("X-Forwarded-For", "203.0.113.10"), ("Authorization", "Bearer secret-admin")],
        )
        .await;
        assert_eq!(code, 200);

        let (code, _) = http_call_raw(addr, "GET", "/totals", &[("X-Forwarded-For", "203.0.113.10")]).await;
        assert_eq!(code, 403);
        let (code, _) = http_call_raw(addr, "GET", "/totals", &[]).await;
        // totals is unset in test_app, so authorized callers get 404 rather than 403
        assert_eq!(code, 404);
        let (code, _) = http_call_raw(
            addr,
            "GET",
            "/totals",
            &[("X-Forwarded-For", "203.0.113.10"), ("Authorization", "Bearer wrong-admin!")],
        )
        .await;
        assert_eq!(code, 403);

        // Constant-time bearer helper checks
        let mut wrong_len = HeaderMap::new();
        wrong_len.insert(header::AUTHORIZATION, "Bearer short".parse().unwrap());
        assert!(!bearer_matches_admin(&app, &wrong_len));
        assert!(bearer_matches_admin(&app, &bearer_headers));

        server.abort();
    }

    async fn http_call_raw(
        addr: SocketAddr,
        method: &str,
        path: &str,
        extra_headers: &[(&str, &str)],
    ) -> (u16, String) {
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let mut req = format!("{method} {path} HTTP/1.1\r\nHost: 127.0.0.1\r\nConnection: close\r\n");
        for (k, v) in extra_headers {
            req.push_str(&format!("{k}: {v}\r\n"));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes()).await.unwrap();
        let mut raw = Vec::new();
        stream.read_to_end(&mut raw).await.unwrap();
        let text = String::from_utf8(raw).unwrap();
        let (head, resp_body) = text.split_once("\r\n\r\n").unwrap();
        let status: u16 = head.lines().next().unwrap().split_whitespace().nth(1).unwrap().parse().unwrap();
        (status, resp_body.to_string())
    }
}
