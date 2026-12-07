//! HTTP endpoints hosted directly by the Rust gateway:
//! - `POST /hooks/kofi`
//! - `POST /hooks/github-sponsors`
//! - `GET /public/support.json`
//! - `GET /maintenance`

use crate::App;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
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
