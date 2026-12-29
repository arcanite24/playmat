//! One browser connection: its own connection to the Java bridge, and every frame between the two.
//!
//! - Calls go to Java unchanged, to a Rust handler, or to both (routes, see `playmat_protocol::routes`).
//! - Java's replies and events come back unchanged, except game views when the gateway makes the state patches.
//! - The gateway watches logins on the connection, so Rust handlers know who calls.
//! - Closing either side closes the other, with the same close code (4001 "signed in elsewhere" included).

use crate::metrics::Metrics;
use crate::states::GameStates;
use crate::App;
use bytes::Bytes;
use futures_util::{SinkExt, StreamExt};
use http::HeaderMap;
use playmat_protocol::handlers::Caller;
use playmat_protocol::jsonrpc::{Outcome, Request};
use playmat_protocol::routes::Route;
use playmat_protocol::Access;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};
use yawc::close::CloseCode;
use yawc::{Frame, HttpRequestBuilder, HttpWebSocket, OpCode, Options, WebSocket};

/// headers a WebSocket handshake makes itself; everything else the browser sent goes on to Java (Origin, cookies,
/// the sign-on header a trusted proxy adds)
const HANDSHAKE_HEADERS: [&str; 10] = [
    "host",
    "connection",
    "upgrade",
    "content-length",
    "sec-websocket-key",
    "sec-websocket-version",
    "sec-websocket-extensions",
    "sec-websocket-accept",
    "x-forwarded-for",
    "x-real-ip",
];

/// what the gateway is waiting for in a reply from Java
enum Pending {
    /// a call routed to both: Java's answer goes to the client, the Rust one is compared with it
    Shadow { method: String, rust: Outcome },
    /// a login: on success, the connection's session (and its message ids) start again
    Login { method: String },
    /// setCapabilities with stateDiffs taken out (the gateway makes the patches): put it back in the reply
    Capabilities { wanted_diffs: bool },
    /// gameStateResync answered by the gateway, passed on to Java as gameResync to send the open question again
    Resync { had_state: bool },
    /// a call the gateway made itself; the reply is not passed on
    Whoami,
    /// a call the gateway made itself whose reply nobody needs
    Ignore,
}

struct Shared {
    caller: Mutex<Caller>,
    /// false from a login until Java says whose session it is (`sessionUserName`): calls answered here wait for it
    identified: tokio::sync::watch::Sender<bool>,
    states: Mutex<GameStates>,
    pending: Mutex<HashMap<String, Pending>>,
    queued_bytes: AtomicUsize,
    limit: Mutex<RateLimit>,
    /// the Rust host's callbacks for this connection, numbered and patched before they go out
    host_events: mpsc::UnboundedSender<Value>,
}

/// The Java bridge's limit on one connection's requests (`ConnectionState.tryAcquire`): a token bucket of 120,
/// refilled at 40 a second. The gateway keeps it for every request, so the calls Rust answers count too; Java's own
/// bucket then never runs out first.
struct RateLimit {
    tokens: f64,
    refilled: std::time::Instant,
    strikes: u32,
}

const RATE_PER_SECOND: f64 = 40.0;
const BURST: f64 = 120.0;
/// `WebSocketServerImpl.MAX_RATE_LIMIT_STRIKES`: refusals before the connection is closed
const MAX_RATE_LIMIT_STRIKES: u32 = 200;

impl RateLimit {
    fn new() -> RateLimit {
        RateLimit { tokens: BURST, refilled: std::time::Instant::now(), strikes: 0 }
    }

    fn try_acquire(&mut self) -> bool {
        let now = std::time::Instant::now();
        self.tokens = (self.tokens + now.duration_since(self.refilled).as_secs_f64() * RATE_PER_SECOND).min(BURST);
        self.refilled = now;
        if self.tokens < 1.0 {
            return false;
        }
        self.tokens -= 1.0;
        true
    }
}

fn id_key(id: &Value) -> String {
    id.to_string()
}

const WHOAMI_ID: &str = "gw:whoami";
const CAPS_ID: &str = "gw:capabilities";

fn next_connection() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Runs one connection until either side closes.
pub async fn run(app: Arc<App>, client: HttpWebSocket, peer: IpAddr, headers: HeaderMap) {
    let metrics = &app.metrics;
    Metrics::add(&metrics.connections_total, 1);
    metrics.connections_open.fetch_add(1, Ordering::Relaxed);
    let ip = crate::net::client_ip(
        peer,
        headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()),
        headers.get("x-real-ip").and_then(|v| v.to_str().ok()),
        &app.config.trusted_proxies,
    );
    let bucket = bucket_of(&ip, metrics.connections_total.load(Ordering::Relaxed));

    let trusted = app.config.trusted_proxies.iter().any(|proxy| proxy.contains(peer));
    let signed_on = if trusted {
        app.sessions.config.trusted_header.as_deref().and_then(|hdr| {
            headers.get(hdr).and_then(|v| v.to_str().ok()).map(str::trim).filter(|s| !s.is_empty()).map(str::to_string)
        })
    } else {
        None
    };
    let java = match &app.config.java_url {
        Some(url) => match connect_java(url, &headers, ip, trusted).await {
            Ok(java) => Some(java),
            Err(error) => {
                Metrics::add(&metrics.upstream_failures, 1);
                warn!("Java bridge unreachable for {ip}: {error}");
                let mut client = client;
                let _ = client.send(Frame::close(CloseCode::Again, "Server not ready")).await;
                metrics.connections_open.fetch_sub(1, Ordering::Relaxed);
                return;
            }
        },
        None => None,
    };

    let conn_id = next_connection();
    let (host_events, mut host_queue) = mpsc::unbounded_channel::<Value>();
    let (hub_tx, mut hub_rx) = mpsc::unbounded_channel::<playmat_platform::session::PushEvent>();
    app.sessions.register_connection(conn_id, &ip.to_string(), hub_tx);
    let shared = Arc::new(Shared {
        host_events,
        caller: Mutex::new(Caller { ip: ip.to_string(), connection: conn_id, signed_on, ..Caller::default() }),
        identified: tokio::sync::watch::Sender::new(true),
        states: Mutex::new(GameStates::new()),
        pending: Mutex::new(HashMap::new()),
        queued_bytes: AtomicUsize::new(0),
        limit: Mutex::new(RateLimit::new()),
    });

    let (mut client_tx, mut client_rx) = client.split();
    // frames for the client and for Java go through queues, so replies from Rust handlers, Java's frames and the
    // gateway's own messages are written by one task each
    let (to_client, mut client_queue) = mpsc::unbounded_channel::<Frame>();
    let (to_java, mut java_queue) = mpsc::unbounded_channel::<Frame>();

    let client_writer = {
        let shared = shared.clone();
        let app = app.clone();
        tokio::spawn(async move {
            while let Some(frame) = client_queue.recv().await {
                let len = frame.payload().len();
                let close = frame.opcode() == OpCode::Close;
                if client_tx.send(frame).await.is_err() {
                    break;
                }
                shared.queued_bytes.fetch_sub(len, Ordering::Relaxed);
                Metrics::add(&app.metrics.frames_to_client, 1);
                Metrics::add(&app.metrics.bytes_to_client, len as u64);
                if close {
                    break;
                }
            }
            let _ = client_tx.close().await;
        })
    };

    let send_client = {
        let shared = shared.clone();
        let to_client = to_client.clone();
        let max = app.config.max_outgoing_bytes;
        let metrics_app = app.clone();
        move |text: String| -> bool {
            let len = text.len();
            let queued = shared.queued_bytes.fetch_add(len, Ordering::Relaxed) + len;
            if max > 0 && queued > max {
                Metrics::add(&metrics_app.metrics.slow_clients_dropped, 1);
                let _ = to_client.send(Frame::close(CloseCode::Policy, "Too slow"));
                return false;
            }
            to_client.send(Frame::text(Bytes::from(text))).is_ok()
        }
    };

    let (java_writer, from_java) = if let Some(java) = java {
        let (mut java_tx, mut java_rx) = java.split();
        let jw = tokio::spawn(async move {
            while let Some(frame) = java_queue.recv().await {
                let close = frame.opcode() == OpCode::Close;
                if java_tx.send(frame).await.is_err() || close {
                    break;
                }
            }
            let _ = java_tx.close().await;
        });
        // the gateway hosts games: Java hands them over on this connection (a client that never sets capabilities too)
        if app.hosts.enabled {
            shared.pending.lock().unwrap().insert(id_key(&Value::from(CAPS_ID)), Pending::Ignore);
            let caps = Request {
                id: Some(Value::from(CAPS_ID)),
                method: "setCapabilities".into(),
                // with this gateway's own id: Java hosts a game between people only when both come through one gateway
                params: vec![json!(["gameHost", format!("gameHost:{}", app.hosts.instance)])],
            };
            let _ = to_java.send(Frame::text(Bytes::from(caps.to_text())));
        }
        let shared = shared.clone();
        let app = app.clone();
        let to_client = to_client.clone();
        let to_java = to_java.clone();
        let send_client = send_client.clone();
        let fj = tokio::spawn(async move {
            while let Some(frame) = java_rx.next().await {
                match frame.opcode() {
                    OpCode::Text => {
                        let text = frame.as_str().to_string();
                        if !on_java_text(&app, &shared, &to_java, &send_client, text) {
                            break;
                        }
                    }
                    OpCode::Close => {
                        let code = frame.close_code().unwrap_or(CloseCode::Normal);
                        let reason = frame.close_reason().ok().flatten().unwrap_or("").to_string();
                        debug!("Java closed {ip}'s connection: {} {reason}", u16::from(code));
                        let _ = to_client.send(Frame::close(code, reason));
                        return;
                    }
                    _ => {}
                }
            }
            let _ = to_client.send(Frame::close(CloseCode::Away, "Server connection lost"));
        });
        (Some(jw), Some(fj))
    } else {
        (None, None)
    };

    // the Rust session hub -> client (push callbacks and CloseCode 4001 duplicate-login eviction)
    let from_hub = {
        let shared = shared.clone();
        let app = app.clone();
        let to_client = to_client.clone();
        let send_client = send_client.clone();
        tokio::spawn(async move {
            while let Some(push) = hub_rx.recv().await {
                match push {
                    playmat_platform::session::PushEvent::Event(event) => {
                        if app.hosts.enabled && event.get("method").and_then(Value::as_str) == Some("HOST_GAME") {
                            let (connection, user) = {
                                let caller = shared.caller.lock().unwrap();
                                (caller.connection, caller.user.clone())
                            };
                            let subscriber = crate::host::Subscriber { connection, events: shared.host_events.clone() };
                            app.hosts.start(&event, subscriber, user, app.config.java_url.clone());
                            continue;
                        }
                        if app.hosts.enabled && event.get("method").and_then(Value::as_str) == Some("HOST_GAME_QUIT") {
                            let user = shared.caller.lock().unwrap().user.clone();
                            if let Some(hosted) = event["objectId"].as_str().and_then(|g| app.hosts.get(g)) {
                                if let Some(seat) = hosted.seat_of(user.as_deref()) {
                                    hosted.call(seat, playmat_host::Call::Quit);
                                }
                            }
                            continue;
                        }
                        let Value::Object(mut event) = event else { continue };
                        let text = {
                            let mut states = shared.states.lock().unwrap();
                            let id = states.next_message_id();
                            event.insert("messageId".into(), Value::from(id));
                            let diffs = app.config.state_diffs && states.is_enabled();
                            match diffs.then(|| states.encode(&event)).flatten() {
                                Some(encoded) => encoded.json,
                                None => Value::Object(event).to_string(),
                            }
                        };
                        if !send_client(text) {
                            break;
                        }
                    }
                    playmat_platform::session::PushEvent::Close { code, reason } => {
                        let _ = to_client.send(Frame::close(CloseCode::from(code), reason));
                        break;
                    }
                }
            }
        })
    };

    // the Rust host -> client: each callback numbered after Java's last, patched as Java's are
    let from_host = {
        let shared = shared.clone();
        let app = app.clone();
        let send_client = send_client.clone();
        tokio::spawn(async move {
            while let Some(event) = host_queue.recv().await {
                let Value::Object(mut event) = event else { continue };
                let text = {
                    let mut states = shared.states.lock().unwrap();
                    let id = states.next_message_id();
                    event.insert("messageId".into(), Value::from(id));
                    let diffs = app.config.state_diffs && states.is_enabled();
                    match diffs.then(|| states.encode(&event)).flatten() {
                        Some(encoded) => encoded.json,
                        None => Value::Object(event).to_string(),
                    }
                };
                if !send_client(text) {
                    break;
                }
            }
        })
    };

    // client -> Java or Rust
    while let Some(frame) = client_rx.next().await {
        match frame.opcode() {
            OpCode::Text => {
                Metrics::add(&app.metrics.frames_from_client, 1);
                let text = frame.as_str().to_string();
                if !on_client_text(&app, &shared, bucket, &to_java, &send_client, text).await {
                    warn!("Closing {ip}'s connection over the request rate limit");
                    let _ = to_client.send(Frame::close(CloseCode::Policy, "Request rate limit exceeded"));
                    let _ = to_java.send(Frame::close(CloseCode::Normal, ""));
                    break;
                }
            }
            OpCode::Close => {
                let code = frame.close_code().unwrap_or(CloseCode::Normal);
                let _ = to_java.send(Frame::close(code, ""));
                break;
            }
            _ => {}
        }
    }
    let _ = to_java.send(Frame::close(CloseCode::Normal, ""));
    drop(to_java);
    if let Some(jw) = java_writer {
        let _ = jw.await;
    }
    if let Some(fj) = from_java {
        fj.abort();
    }
    from_hub.abort();
    from_host.abort();
    app.sessions.unregister_connection(conn_id);
    // send_client and the Java reader hold senders too: a close frame ends the writer whoever still holds one
    let _ = to_client.send(Frame::close(CloseCode::Normal, ""));
    drop(send_client);
    drop(to_client);
    let _ = client_writer.await;
    let caller = shared.caller.lock().unwrap().clone();
    if caller.user.is_some() {
        app.handlers.session_ended(&caller);
    }
    app.metrics.connections_open.fetch_sub(1, Ordering::Relaxed);
}

/// 0–99, fixed for the connection: picks it in or out of a rollout
fn bucket_of(ip: &IpAddr, serial: u64) -> u8 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    ip.hash(&mut hasher);
    serial.hash(&mut hasher);
    (hasher.finish() % 100) as u8
}

/// Java believes the gateway (loopback) about forwarded headers, the sign-on header among them: only a trusted
/// proxy's are passed on, and from anyone else just the ones a browser sends
const UNTRUSTED_HEADERS: [&str; 3] = ["origin", "user-agent", "accept-language"];

async fn connect_java(
    java_url: &url::Url,
    headers: &HeaderMap,
    ip: IpAddr,
    trusted: bool,
) -> anyhow::Result<WebSocket<yawc::MaybeTlsStream<tokio::net::TcpStream>>> {
    let mut request = HttpRequestBuilder::new();
    for (name, value) in headers {
        let pass = if trusted {
            !HANDSHAKE_HEADERS.contains(&name.as_str())
        } else {
            UNTRUSTED_HEADERS.contains(&name.as_str())
        };
        if pass {
            request = request.header(name, value);
        }
    }
    // Java trusts these from the gateway: they name the client the gateway believes
    request = request.header("X-Forwarded-For", ip.to_string()).header("X-Real-IP", ip.to_string());
    let options =
        Options::default().without_compression().with_limits(64 * 1024 * 1024, 64 * 1024 * 1024).with_no_delay();
    let java = WebSocket::connect(java_url.clone()).with_options(options).with_request(request).await?;
    Ok(java)
}

/// a frame from Java; false when the client is gone
fn on_java_text(
    app: &App,
    shared: &Shared,
    to_java: &mpsc::UnboundedSender<Frame>,
    send_client: &impl Fn(String) -> bool,
    text: String,
) -> bool {
    // replies start with "jsonrpc" (the bridge writes it first); anything else is an event
    if text.starts_with("{\"jsonrpc\"") {
        if shared.pending.lock().unwrap().is_empty() {
            return send_client(text);
        }
        let Ok(reply) = serde_json::from_str::<Value>(&text) else { return send_client(text) };
        let pending = reply.get("id").and_then(|id| shared.pending.lock().unwrap().remove(&id_key(id)));
        return match pending {
            None => send_client(text),
            Some(pending) => on_reply(app, shared, to_java, send_client, reply, text, pending),
        };
    }
    // Java's message ids, so the host's callbacks come after them
    if let Some(id) = message_id(&text) {
        shared.states.lock().unwrap().sent(id);
    }
    if app.hosts.enabled && text.contains("\"HOST_GAME") {
        if let Ok(event) = serde_json::from_str::<Value>(&text) {
            if event["method"] == "HOST_GAME" {
                let (connection, user) = {
                    let caller = shared.caller.lock().unwrap();
                    (caller.connection, caller.user.clone())
                };
                let subscriber = crate::host::Subscriber { connection, events: shared.host_events.clone() };
                app.hosts.start(&event, subscriber, user, app.config.java_url.clone());
                // the client never sees it
                return true;
            }
            if event["method"] == "HOST_GAME_QUIT" {
                // Java leaves a hosted game for its player (a solo save, "Try this turn again"): the host ends it as
                // their quit
                let user = shared.caller.lock().unwrap().user.clone();
                if let Some(hosted) = event["objectId"].as_str().and_then(|g| app.hosts.get(g)) {
                    if let Some(seat) = hosted.seat_of(user.as_deref()) {
                        hosted.call(seat, playmat_host::Call::Quit);
                    }
                }
                return true;
            }
        }
    }
    let diffs = app.config.state_diffs && shared.states.lock().unwrap().is_enabled();
    if !diffs {
        return send_client(text);
    }
    let Ok(Value::Object(event)) = serde_json::from_str::<Value>(&text) else { return send_client(text) };
    let mut states = shared.states.lock().unwrap();
    if let Some(id) = event.get("messageId").and_then(Value::as_i64) {
        states.sent(id);
    }
    match states.encode(&event) {
        None => send_client(text),
        Some(encoded) => {
            let metrics = &app.metrics;
            Metrics::add(if encoded.patch { &metrics.state_patches } else { &metrics.state_complete }, 1);
            Metrics::add(&metrics.state_full_bytes, encoded.full_chars as u64);
            Metrics::add(&metrics.state_sent_bytes, encoded.json.len() as u64);
            send_client(encoded.json)
        }
    }
}

/// an event's `messageId`, read without parsing the whole event
fn message_id(text: &str) -> Option<i64> {
    let at = text.rfind("\"messageId\":")? + 12;
    let digits: String = text[at..].chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

fn on_reply(
    app: &App,
    shared: &Shared,
    to_java: &mpsc::UnboundedSender<Frame>,
    send_client: &impl Fn(String) -> bool,
    mut reply: Value,
    text: String,
    pending: Pending,
) -> bool {
    match pending {
        Pending::Shadow { method, rust } => {
            let java = Outcome::from_reply(&reply);
            let difference = match (&java, &rust) {
                (Some(Outcome::Result(a)), Outcome::Result(b)) => app.handlers.difference(&method, a, b),
                (Some(Outcome::Error { code: a, .. }), Outcome::Error { code: b, .. }) if a == b => None,
                _ => Some(format!(
                    "java {}, rust {}",
                    truncate(&format!("{java:?}"), 300),
                    truncate(&format!("{rust:?}"), 300)
                )),
            };
            app.metrics.shadow(&method, difference.is_none());
            if let Some(difference) = difference {
                warn!("shadow {method}: Rust answered differently at {difference}");
                app.note_difference(&method, &difference);
            }
            send_client(text)
        }
        Pending::Login { method } => {
            if reply.get("result") == Some(&Value::Bool(true)) {
                shared.states.lock().unwrap().new_session();
                {
                    let mut caller = shared.caller.lock().unwrap();
                    caller.admin = method == "connectAdmin";
                    caller.user = if caller.admin { Some("Admin".into()) } else { None };
                    caller.account = app.accounts.load(Ordering::Relaxed) && !caller.admin;
                }
                if method != "connectAdmin" {
                    shared.identified.send_replace(false);
                    shared.pending.lock().unwrap().insert(id_key(&Value::from(WHOAMI_ID)), Pending::Whoami);
                    let whoami = Request {
                        id: Some(Value::from(WHOAMI_ID)),
                        method: "sessionUserName".into(),
                        params: vec![Value::from("")],
                    };
                    let _ = to_java.send(Frame::text(Bytes::from(whoami.to_text())));
                }
            }
            send_client(text)
        }
        Pending::Capabilities { wanted_diffs } => {
            if let Some(Value::Array(on)) = reply.get_mut("result") {
                // the gateway's own
                on.retain(|c| c.as_str() != Some("gameHost"));
                if wanted_diffs && !on.iter().any(|c| c.as_str() == Some("stateDiffs")) {
                    on.push(Value::from("stateDiffs"));
                }
            }
            shared.states.lock().unwrap().set_enabled(wanted_diffs);
            send_client(reply.to_string())
        }
        Pending::Resync { had_state } => {
            if had_state {
                if let Some(result) = reply.get_mut("result") {
                    *result = Value::Bool(true);
                }
            }
            send_client(reply.to_string())
        }
        Pending::Ignore => true,
        Pending::Whoami => {
            if let Some(Value::String(user)) = reply.get("result") {
                shared.caller.lock().unwrap().user = Some(user.clone());
            }
            shared.identified.send_replace(true);
            true
        }
    }
}

async fn on_client_text<S: Fn(String) -> bool + Clone + Send + Sync + 'static>(
    app: &Arc<App>,
    shared: &Arc<Shared>,
    bucket: u8,
    to_java: &mpsc::UnboundedSender<Frame>,
    send_client: &S,
    text: String,
) -> bool {
    if text.len() > app.config.max_message_bytes {
        if app.config.java_url.is_some() {
            // Java answers it (too large); pass it on so the error is the same
            let _ = to_java.send(Frame::text(Bytes::from(text)));
        } else {
            send_client(
                json!({"jsonrpc": "2.0", "error": {"code": -32600, "message": "Message too large"}}).to_string(),
            );
        }
        return true;
    }
    let Some(request) = Request::parse(&text) else {
        if app.config.java_url.is_some() {
            // not JSON, a batch, no method: the Java bridge gives the error
            let _ = to_java.send(Frame::text(Bytes::from(text)));
        } else {
            send_client(
                json!({"jsonrpc": "2.0", "error": {"code": -32700, "message": "Invalid JSON-RPC request"}}).to_string(),
            );
        }
        return true;
    };
    {
        let mut limit = shared.limit.lock().unwrap();
        if !limit.try_acquire() {
            limit.strikes += 1;
            Metrics::add(&app.metrics.rate_limited, 1);
            let error = json!({"code": -32003, "message": "Too many requests, slow down"});
            send_client(match &request.id {
                Some(id) => json!({"jsonrpc": "2.0", "id": id, "error": error}).to_string(),
                None => json!({"jsonrpc": "2.0", "error": error}).to_string(),
            });
            return limit.strikes <= MAX_RATE_LIMIT_STRIKES;
        }
    }
    handle_request(app, shared, bucket, to_java, send_client, text, request).await;
    true
}

async fn handle_request<S: Fn(String) -> bool + Clone + Send + Sync + 'static>(
    app: &Arc<App>,
    shared: &Arc<Shared>,
    bucket: u8,
    to_java: &mpsc::UnboundedSender<Frame>,
    send_client: &S,
    text: String,
    request: Request,
) {
    let info = playmat_protocol::method(&request.method);
    let gateway_diffs = app.config.state_diffs;

    let standalone = app.config.java_url.is_none();
    let route = if standalone {
        Route::Rust
    } else {
        match app.config.routes.route(&request.method, bucket) {
            Route::Java => Route::Java,
            _ if !app.handlers.handles(&request.method) => Route::Java,
            route => route,
        }
    };

    // calls the gateway takes part in when proxying to Java
    if route != Route::Rust {
        if let Some(id) = &request.id {
            if info.map(|m| m.access == Access::Establish).unwrap_or(false) {
                shared.pending.lock().unwrap().insert(id_key(id), Pending::Login { method: request.method.clone() });
            }
        }
    }
    // the games the Rust host plays take their calls here
    if app.hosts.enabled {
        if matches!(request.method.as_str(), "hostGameEnded" | "hostGameTurn" | "hostGameAssisted") {
            // internal gateway callbacks, never callable by clients
            if let Some(id) = &request.id {
                send_client(
                    json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}})
                        .to_string(),
                );
            }
            return;
        }
        if let Some(reply) = hosted_call(app, shared, send_client, &request) {
            let Some(id) = request.id.clone() else { return };
            match reply {
                HostReply::Now(result) => {
                    send_client(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string());
                }
                HostReply::Later(answer) => {
                    // the host answers at its next look at the player's calls (advice can think for seconds)
                    let send_client = send_client.clone();
                    tokio::task::spawn_blocking(move || {
                        let reply = match answer.recv_timeout(std::time::Duration::from_secs(30)) {
                            Ok(Ok(result)) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                            Ok(Err(why)) => {
                                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": why}})
                            }
                            Err(_) => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602,
                                "message": "Ask when the game waits for you to act."}}),
                        };
                        send_client(reply.to_string());
                    });
                }
            }
            return;
        }
    }
    match request.method.as_str() {
        "setCapabilities" if route == Route::Rust => {
            let asked: Vec<Value> = request.params.first().and_then(Value::as_array).cloned().unwrap_or_default();
            let wanted_diffs = gateway_diffs && asked.iter().any(|c| c.as_str() == Some("stateDiffs"));
            shared.states.lock().unwrap().set_enabled(wanted_diffs);
            let mut enabled = Vec::new();
            if wanted_diffs {
                enabled.push(Value::from("stateDiffs"));
            }
            Metrics::add(&app.metrics.requests_rust, 1);
            if let Some(id) = &request.id {
                send_client(json!({"jsonrpc": "2.0", "id": id, "result": enabled}).to_string());
            }
            return;
        }
        "setCapabilities" if gateway_diffs || app.hosts.enabled => {
            let asked: Vec<Value> = request.params.first().and_then(Value::as_array).cloned().unwrap_or_default();
            let wanted_diffs = gateway_diffs && asked.iter().any(|c| c.as_str() == Some("stateDiffs"));
            let mut rest: Vec<Value> = asked
                .into_iter()
                .filter(|c| {
                    let ours = c.as_str().is_some_and(|c| c == "gameHost" || c.starts_with("gameHost:"));
                    let diffs = gateway_diffs && c.as_str() == Some("stateDiffs");
                    !ours && !diffs
                })
                .collect();
            if app.hosts.enabled {
                rest.push(Value::from("gameHost"));
                rest.push(Value::from(format!("gameHost:{}", app.hosts.instance)));
            }
            match &request.id {
                Some(id) => {
                    shared.pending.lock().unwrap().insert(id_key(id), Pending::Capabilities { wanted_diffs });
                }
                None => shared.states.lock().unwrap().set_enabled(wanted_diffs),
            }
            let forwarded = Request { params: vec![Value::Array(rest)], ..request };
            Metrics::add(&app.metrics.requests_java, 1);
            let _ = to_java.send(Frame::text(Bytes::from(forwarded.to_text())));
            return;
        }
        "gameStateResync" if route == Route::Rust => {
            let game_id = request.params.first().and_then(Value::as_str).unwrap_or_default().to_string();
            let resync = shared.states.lock().unwrap().resync(&game_id);
            let had_state = resync.is_some();
            if let Some(state) = resync {
                Metrics::add(&app.metrics.state_resyncs, 1);
                send_client(state);
            }
            Metrics::add(&app.metrics.requests_rust, 1);
            if let Some(id) = &request.id {
                send_client(json!({"jsonrpc": "2.0", "id": id, "result": had_state}).to_string());
            }
            return;
        }
        "gameStateResync" if gateway_diffs && shared.states.lock().unwrap().is_enabled() => {
            let game_id = request.params.first().and_then(Value::as_str).unwrap_or_default().to_string();
            let resync = shared.states.lock().unwrap().resync(&game_id);
            let had_state = resync.is_some();
            if let Some(state) = resync {
                Metrics::add(&app.metrics.state_resyncs, 1);
                send_client(state);
            }
            if let Some(id) = &request.id {
                shared.pending.lock().unwrap().insert(id_key(id), Pending::Resync { had_state });
            }
            let forwarded = Request { method: "gameResync".into(), ..request };
            Metrics::add(&app.metrics.requests_java, 1);
            let _ = to_java.send(Frame::text(Bytes::from(forwarded.to_text())));
            return;
        }
        "gameWatchStop" | "replayStop" if gateway_diffs => {
            if let Some(game_id) = request.params.first().and_then(Value::as_str) {
                shared.states.lock().unwrap().forget(game_id);
            }
        }
        "disconnectSession" | "playerLogout" if route != Route::Rust => {
            let caller = {
                let mut current = shared.caller.lock().unwrap();
                let (ip, connection, signed_on) = (current.ip.clone(), current.connection, current.signed_on.clone());
                std::mem::replace(&mut *current, Caller { ip, connection, signed_on, ..Caller::default() })
            };
            if caller.user.is_some() {
                app.handlers.session_ended(&caller);
            }
        }
        _ => {}
    }

    if route == Route::Java {
        Metrics::add(&app.metrics.requests_java, 1);
        let _ = to_java.send(Frame::text(Bytes::from(text)));
    } else if app.handlers.slow(&request.method) {
        let (app, shared, to_java, send_client) = (app.clone(), shared.clone(), to_java.clone(), send_client.clone());
        tokio::spawn(async move { answer(&app, &shared, route, &to_java, &send_client, text, request).await });
    } else {
        answer(app, shared, route, to_java, send_client, text, request).await;
    }
}

/// A hosted game call's reply: now, or the host's answer to come (or why not)
enum HostReply {
    Now(Value),
    Later(std::sync::mpsc::Receiver<Result<Value, String>>),
}

/// A call about a game the Rust host plays: passed to the host as its user's seat's, and its reply. None: not such a
/// call.
fn hosted_call(
    app: &App,
    shared: &Shared,
    send_client: &impl Fn(String) -> bool,
    request: &Request,
) -> Option<HostReply> {
    use HostReply::Now;
    let method = request.method.as_str();
    // the game's chat: its log comes from the host, and nobody else is in it
    if matches!(method, "chatJoin" | "chatLeave" | "chatSendMessage") {
        let chat = request.params.first().and_then(Value::as_str)?;
        let game_id = app.hosts.game_of_chat(chat)?;
        if method == "chatSendMessage" {
            // the player's line, back to them as Java's chat sends it (MageServerImpl.chatSendMessage)
            let user = shared.caller.lock().unwrap().user.clone();
            let message = request.params.get(2).and_then(Value::as_str).unwrap_or("");
            if let (Some(user), Some(hosted)) = (user, app.hosts.get(&game_id)) {
                if !message.trim().is_empty() {
                    hosted.say(crate::host::talk(chat, &user, message));
                }
            }
        }
        return Some(Now(Value::Bool(true)));
    }
    let at = crate::host::game_param(method)?;
    let game_id = request.params.get(at).and_then(Value::as_str)?;
    let hosted = app.hosts.get(game_id)?;
    let connection = shared.caller.lock().unwrap().connection;
    match method {
        // a spectator: the game is the host's, so Java has no game to watch (`GameManager.watchGame`)
        "gameWatchStart" => {
            let Some(user) = shared.caller.lock().unwrap().user.clone() else { return Some(Now(Value::Bool(false))) };
            let subscriber = crate::host::Subscriber { connection, events: shared.host_events.clone() };
            return Some(Now(Value::Bool(hosted.watch(game_id, subscriber, user))));
        }
        "gameWatchStop" => {
            hosted.unwatch(connection);
            shared.states.lock().unwrap().forget(game_id);
            return Some(Now(Value::Bool(true)));
        }
        "gameWatchers" => return Some(Now(json!(hosted.watcher_names()))),
        "chatFindByGame" => return Some(Now(Value::from(hosted.chat_id.clone()))),
        _ => {}
    }
    // the rest are a player's: their seat's, by their user name
    let user = shared.caller.lock().unwrap().user.clone();
    let Some(seat) = hosted.seat_of(user.as_deref()) else {
        // not a player of the game: nothing of theirs to send it
        return Some(Now(Value::Bool(false)));
    };
    match method {
        "gameJoin" => {
            // this connection gets the seat's callbacks from now on, as do the player's other tabs
            hosted.subscribe(seat, crate::host::Subscriber { connection, events: shared.host_events.clone() });
        }
        "gameAdvise" => {
            let skill = request.params.get(2).and_then(Value::as_u64).unwrap_or(6) as u32;
            let (tx, rx) = std::sync::mpsc::channel();
            let (out, answer) = std::sync::mpsc::channel();
            hosted.call(seat, playmat_host::Call::Advise(skill.clamp(1, 10), tx));
            // a Career game's hint (its advice says how many are left) is counted by Java at once
            let tell = (
                tokio::runtime::Handle::current(),
                app.config.java_url.clone(),
                game_id.to_string(),
                hosted.token().to_string(),
            );
            std::thread::spawn(move || {
                if let Ok(advice) = rx.recv_timeout(std::time::Duration::from_secs(30)) {
                    if advice.get("hintsLeft").is_some() {
                        let (handle, java_url, game_id, token) = tell;
                        handle.spawn(crate::host::assisted(java_url, game_id, token, "hint"));
                    }
                    let _ = out.send(Ok(advice));
                }
            });
            return Some(HostReply::Later(answer));
        }
        "gamePractice" => {
            let p = |i: usize| request.params.get(i).cloned().unwrap_or(Value::Null);
            let tool = p(2).as_str().unwrap_or("").to_string();
            let card = p(3).as_str().map(str::to_string);
            let amount = p(4).as_i64().unwrap_or(1) as i32;
            let (tx, rx) = std::sync::mpsc::channel();
            let (out, answer) = std::sync::mpsc::channel();
            hosted.call(seat, playmat_host::Call::Practice(tool, card, amount, Some(tx)));
            std::thread::spawn(move || {
                if let Ok(problem) = rx.recv_timeout(std::time::Duration::from_secs(30)) {
                    let _ = out.send(if problem.is_empty() { Ok(Value::Bool(true)) } else { Err(problem) });
                }
            });
            return Some(HostReply::Later(answer));
        }
        "aiEvalReply" => {
            let request_id = request.params.get(1).and_then(Value::as_u64).unwrap_or(0);
            let outputs = request.params.get(2).unwrap_or(&Value::Null);
            let error = request.params.get(3).and_then(Value::as_str);
            return Some(Now(Value::Bool(hosted.ai_eval_reply(request_id, outputs, error))));
        }
        "gameStateResync" => {
            let state = shared.states.lock().unwrap().resync(game_id);
            if let Some(state) = state {
                send_client(state);
            }
        }
        _ => {}
    }
    if let Some(call) = crate::host::call_of(method, &request.params) {
        hosted.call(seat, call);
    }
    Some(Now(Value::Bool(true)))
}

/// a call routed `rust` or `shadow`
async fn answer(
    app: &App,
    shared: &Shared,
    route: Route,
    to_java: &mpsc::UnboundedSender<Frame>,
    send_client: &impl Fn(String) -> bool,
    text: String,
    request: Request,
) {
    match route {
        Route::Java => {
            Metrics::add(&app.metrics.requests_java, 1);
            let _ = to_java.send(Frame::text(Bytes::from(text)));
        }
        Route::Rust => {
            let caller = identified_caller(shared).await;
            if app.config.java_url.is_none() {
                if let Some(info) = playmat_protocol::method(&request.method) {
                    if info.access == Access::Session && caller.user.is_none() {
                        if let Some(id) = &request.id {
                            send_client(
                                Outcome::error(
                                    playmat_protocol::jsonrpc::NOT_AUTHORIZED,
                                    "Not connected. Log in first",
                                )
                                .reply(id),
                            );
                        }
                        return;
                    }
                }
            }
            if app.config.java_url.is_none() && request.method == "roomLeaveTableOrTournament" {
                let table_id = request.params.get(2).and_then(Value::as_str).unwrap_or("");
                if !table_id.is_empty() {
                    if let Some(table) = app.lobby.as_ref().and_then(|l| l.table_by_id(table_id)) {
                        if let Some(game_id) = table.game_id.as_deref() {
                            if let Some(hosted) = app.hosts.get(game_id) {
                                if let Some(seat) = hosted.seat_of(caller.user.as_deref()) {
                                    hosted.call(seat, playmat_host::Call::Quit);
                                    Metrics::add(&app.metrics.requests_rust, 1);
                                    if let Some(id) = &request.id {
                                        send_client(Outcome::Result(Value::Bool(true)).reply(id));
                                    }
                                    return;
                                }
                            }
                        }
                    }
                }
            }
            let outcome = app.handlers.call(&caller, &request).await;
            if outcome == Outcome::Declined {
                if app.config.java_url.is_some() {
                    app.metrics.declined(&request.method);
                    Metrics::add(&app.metrics.requests_java, 1);
                    let _ = to_java.send(Frame::text(Bytes::from(text)));
                } else if let Some(id) = &request.id {
                    send_client(Outcome::error(playmat_protocol::jsonrpc::INVALID_PARAMS, "Invalid request").reply(id));
                }
                return;
            }
            // When login succeeded in Rust, synchronize connection Caller & reset state diff cache
            let mut logged_in_user: Option<String> = None;
            if matches!(request.method.as_str(), "connectUser" | "connectAdmin")
                && outcome == Outcome::Result(Value::Bool(true))
            {
                if let Some((user, admin, account, sid)) = app.sessions.caller_for_connection(caller.connection) {
                    shared.states.lock().unwrap().new_session();
                    if request.method == "connectUser" {
                        logged_in_user = user.clone();
                    }
                    let mut c = shared.caller.lock().unwrap();
                    c.user = user;
                    c.admin = admin;
                    c.account = account;
                    c.session_id = sid;
                }
            }
            if matches!(request.method.as_str(), "disconnectSession" | "playerLogout") {
                let ended = {
                    let mut current = shared.caller.lock().unwrap();
                    let (ip, connection, signed_on) =
                        (current.ip.clone(), current.connection, current.signed_on.clone());
                    std::mem::replace(&mut *current, Caller { ip, connection, signed_on, ..Caller::default() })
                };
                if ended.user.is_some() {
                    app.handlers.session_ended(&ended);
                }
            }
            Metrics::add(&app.metrics.requests_rust, 1);
            if let Some(id) = &request.id {
                send_client(outcome.reply(id));
            }
            if app.config.java_url.is_none() {
                if let (Some(user), Some(lobby)) = (logged_in_user.as_deref(), app.lobby.as_ref()) {
                    for (table_id, game_id, player_id, table_name) in lobby.active_games_for_user(user) {
                        if app.hosts.get(&game_id).is_some() {
                            app.sessions.push_to_connection(
                                caller.connection,
                                json!({
                                    "method": "START_GAME",
                                    "objectId": game_id,
                                    "data": {
                                        "gameId": game_id,
                                        "playerId": player_id,
                                        "currentTableId": table_id,
                                        "gameType": table_name,
                                    }
                                }),
                            );
                        }
                    }
                }
            }
        }
        Route::Shadow => {
            let caller = identified_caller(shared).await;
            if !app.config.shadows(caller.user.as_deref()) {
                Metrics::add(&app.metrics.requests_java, 1);
                let _ = to_java.send(Frame::text(Bytes::from(text)));
                return;
            }
            let rust = app.handlers.shadow(&caller, &request).await;
            if rust == Outcome::Declined {
                app.metrics.declined(&request.method);
                Metrics::add(&app.metrics.requests_java, 1);
                let _ = to_java.send(Frame::text(Bytes::from(text)));
                return;
            }
            Metrics::add(&app.metrics.requests_shadow, 1);
            if let Some(id) = &request.id {
                shared
                    .pending
                    .lock()
                    .unwrap()
                    .insert(id_key(id), Pending::Shadow { method: request.method.clone(), rust });
            }
            let _ = to_java.send(Frame::text(Bytes::from(text)));
        }
    }
}

/// The caller once a login's user name is known. A client may call right after the login's answer, before the
/// gateway's own question about the name is back; Java would know already.
async fn identified_caller(shared: &Shared) -> Caller {
    let mut identified = shared.identified.subscribe();
    let wait = identified.wait_for(|known| *known);
    if tokio::time::timeout(std::time::Duration::from_secs(10), wait).await.is_err() {
        warn!("no sessionUserName answer from Java in 10 s");
    }
    shared.caller.lock().unwrap().clone()
}

fn truncate(text: &str, max: usize) -> String {
    if text.len() <= max {
        return text.to_string();
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &text[..end])
}

pub fn log_start(app: &App) {
    let upstream = app.config.java_url.as_ref().map(ToString::to_string).unwrap_or_else(|| "standalone (Rust)".into());
    info!(
        "Gateway on {} for {}; state patches made {}; routes: {}; shadow for {}",
        app.config.listen,
        upstream,
        if app.config.state_diffs { "here" } else { "by Java" },
        app.config.routes.describe(),
        app.config.shadow_users.as_ref().map(|u| u.join(", ")).unwrap_or_else(|| "everyone".into())
    );
}
