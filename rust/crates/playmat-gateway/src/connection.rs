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
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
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

/// one tracked entry waiting for a reply from Java
struct PendingEntry {
    /// original client request id to restore on reply (None for gateway-originated requests)
    orig_id: Option<Value>,
    kind: Pending,
}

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
    Whoami { generation: u64 },
    /// a call the gateway made itself whose reply nobody needs
    Ignore,
}

struct Shared {
    caller: Mutex<Caller>,
    /// false from a login until Java says whose session it is (`sessionUserName`): calls answered here wait for it
    identified: tokio::sync::watch::Sender<bool>,
    /// incremented on each login and logout so stale `sessionUserName` replies are ignored
    login_gen: AtomicU64,
    /// monotonic sequence for gateway-assigned upstream JSON-RPC ids (`gw:<n>`)
    next_gw_id: AtomicU64,
    states: Mutex<GameStates>,
    pending: Mutex<HashMap<String, PendingEntry>>,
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

const GW_ID_PREFIX: &str = "gw:";
const MAX_CHAT_MESSAGE_CHARS: usize = 500;

fn next_gw_id(shared: &Shared) -> String {
    let n = shared.next_gw_id.fetch_add(1, Ordering::Relaxed);
    format!("{GW_ID_PREFIX}{n}")
}

fn is_reserved_client_id(id: &Value) -> bool {
    id.as_str().is_some_and(|s| s.starts_with(GW_ID_PREFIX))
}

fn next_connection() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

pub(crate) fn join_forwarded_for(headers: &HeaderMap) -> Option<String> {
    let values: Vec<&str> = headers.get_all("x-forwarded-for").iter().filter_map(|v| v.to_str().ok()).collect();
    (!values.is_empty()).then(|| values.join(", "))
}

pub(crate) fn extract_signed_on(headers: &HeaderMap, header_name: Option<&str>, strip_domain: bool) -> Option<String> {
    let hdr = header_name?;
    let raw = headers.get(hdr).and_then(|v| v.to_str().ok()).map(str::trim).filter(|s| !s.is_empty())?;
    let value = if strip_domain { raw.split_once('@').map(|(user, _)| user.trim()).unwrap_or(raw) } else { raw };
    (!value.is_empty()).then(|| value.to_string())
}

/// Runs one connection until either side closes.
pub async fn run(app: Arc<App>, client: HttpWebSocket, peer: IpAddr, headers: HeaderMap) {
    let metrics = &app.metrics;
    Metrics::add(&metrics.connections_total, 1);
    metrics.connections_open.fetch_add(1, Ordering::Relaxed);
    let xff_joined = join_forwarded_for(&headers);
    let ip = crate::net::client_ip(
        peer,
        xff_joined.as_deref(),
        headers.get("x-real-ip").and_then(|v| v.to_str().ok()),
        &app.config.trusted_proxies,
    );
    let bucket = bucket_of(&ip, metrics.connections_total.load(Ordering::Relaxed));

    let trusted = app.config.trusted_proxies.iter().any(|proxy| proxy.contains(peer));
    let signed_on = if trusted {
        extract_signed_on(&headers, app.sessions.config.trusted_header.as_deref(), app.config.strip_header_domain)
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
        login_gen: AtomicU64::new(0),
        next_gw_id: AtomicU64::new(1),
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
            let caps_id = next_gw_id(&shared);
            shared
                .pending
                .lock()
                .unwrap()
                .insert(id_key(&Value::from(caps_id.as_str())), PendingEntry { orig_id: None, kind: Pending::Ignore });
            let caps = Request {
                id: Some(Value::from(caps_id)),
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
            Some(entry) => on_reply(app, shared, to_java, send_client, reply, entry),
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
    entry: PendingEntry,
) -> bool {
    if let (Some(orig_id), Some(obj)) = (entry.orig_id, reply.as_object_mut()) {
        obj.insert("id".into(), orig_id);
    }
    match entry.kind {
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
            send_client(reply.to_string())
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
                let generation = shared.login_gen.fetch_add(1, Ordering::Relaxed) + 1;
                if method != "connectAdmin" {
                    shared.identified.send_replace(false);
                    let whoami_id = next_gw_id(shared);
                    shared.pending.lock().unwrap().insert(
                        id_key(&Value::from(whoami_id.as_str())),
                        PendingEntry { orig_id: None, kind: Pending::Whoami { generation } },
                    );
                    let whoami = Request {
                        id: Some(Value::from(whoami_id)),
                        method: "sessionUserName".into(),
                        params: vec![Value::from("")],
                    };
                    let _ = to_java.send(Frame::text(Bytes::from(whoami.to_text())));
                } else {
                    shared.identified.send_replace(true);
                }
            }
            send_client(reply.to_string())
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
        Pending::Whoami { generation } => {
            if generation == shared.login_gen.load(Ordering::Relaxed) {
                if let Some(Value::String(user)) = reply.get("result") {
                    shared.caller.lock().unwrap().user = Some(user.clone());
                }
                shared.identified.send_replace(true);
            }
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
    let too_large = text.len() > app.config.max_message_bytes;
    {
        let mut limit = shared.limit.lock().unwrap();
        if !limit.try_acquire() {
            limit.strikes += 1;
            Metrics::add(&app.metrics.rate_limited, 1);
            let error = json!({"code": -32003, "message": "Too many requests, slow down"});
            let id = (!too_large).then(|| Request::parse(&text).and_then(|r| r.id)).flatten();
            send_client(match id {
                Some(id) => json!({"jsonrpc": "2.0", "id": id, "error": error}).to_string(),
                None => json!({"jsonrpc": "2.0", "error": error}).to_string(),
            });
            return limit.strikes <= MAX_RATE_LIMIT_STRIKES;
        }
    }
    if too_large {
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
    // internal gateway callbacks are never callable by external clients, even when XMAGE_RUST_HOST=false
    if matches!(request.method.as_str(), "hostGameEnded" | "hostGameTurn" | "hostGameAssisted") {
        if let Some(id) = &request.id {
            send_client(
                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32601, "message": "Method not found"}})
                    .to_string(),
            );
        }
        return;
    }

    let standalone = app.config.java_url.is_none();
    if !standalone {
        if let Some(id) = &request.id {
            if is_reserved_client_id(id) || shared.pending.lock().unwrap().contains_key(&id_key(id)) {
                send_client(
                    json!({
                        "jsonrpc": "2.0",
                        "id": id,
                        "error": {"code": -32600, "message": "Invalid or duplicate request id"},
                    })
                    .to_string(),
                );
                return;
            }
        }
    }

    let info = playmat_protocol::method(&request.method);
    let gateway_diffs = app.config.state_diffs;

    // the games the Rust host plays take their calls here
    if app.hosts.enabled {
        if let Some(reply) = hosted_call(app, shared, send_client, &request).await {
            let Some(id) = request.id.clone() else { return };
            match reply {
                HostReply::Now(result) => {
                    send_client(json!({"jsonrpc": "2.0", "id": id, "result": result}).to_string());
                }
                HostReply::Error(code, message) => {
                    send_client(Outcome::error(code, &message).reply(&id));
                }
                HostReply::Later(answer) => {
                    // the host answers at its next look at the player's calls (advice can think for seconds)
                    let send_client = send_client.clone();
                    tokio::spawn(async move {
                        let reply = match tokio::time::timeout(std::time::Duration::from_secs(30), answer).await {
                            Ok(Ok(Ok(result))) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
                            Ok(Ok(Err(why))) => {
                                json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602, "message": why}})
                            }
                            _ => json!({"jsonrpc": "2.0", "id": id, "error": {"code": -32602,
                                "message": "Ask when the game waits for you to act."}}),
                        };
                        send_client(reply.to_string());
                    });
                }
            }
            return;
        }
    }

    let route = if standalone {
        Route::Rust
    } else {
        match app.config.routes.route(&request.method, bucket) {
            Route::Java => Route::Java,
            _ if !app.handlers.handles(&request.method) => Route::Java,
            route => route,
        }
    };

    // calls the gateway takes part in when proxying to Java: rewrite their upstream id to a unique `gw:<n>` so
    // an earlier client request with the same id cannot spoof a login reply
    let mut request = request;
    let mut text = text;
    let mut login_tracked = false;
    if route != Route::Rust && info.map(|m| m.access == Access::Establish).unwrap_or(false) {
        if let Some(orig_id) = request.id.clone() {
            let gw_id = next_gw_id(shared);
            shared.pending.lock().unwrap().insert(
                id_key(&Value::from(gw_id.as_str())),
                PendingEntry { orig_id: Some(orig_id), kind: Pending::Login { method: request.method.clone() } },
            );
            request.id = Some(Value::from(gw_id));
            text = request.to_text();
            login_tracked = true;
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
            let forwarded_id = match &request.id {
                Some(orig_id) => {
                    let gw_id = next_gw_id(shared);
                    shared.pending.lock().unwrap().insert(
                        id_key(&Value::from(gw_id.as_str())),
                        PendingEntry { orig_id: Some(orig_id.clone()), kind: Pending::Capabilities { wanted_diffs } },
                    );
                    Some(Value::from(gw_id))
                }
                None => {
                    shared.states.lock().unwrap().set_enabled(wanted_diffs);
                    None
                }
            };
            let forwarded = Request { id: forwarded_id, params: vec![Value::Array(rest)], ..request };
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
            let forwarded_id = match &request.id {
                Some(orig_id) => {
                    let gw_id = next_gw_id(shared);
                    shared.pending.lock().unwrap().insert(
                        id_key(&Value::from(gw_id.as_str())),
                        PendingEntry { orig_id: Some(orig_id.clone()), kind: Pending::Resync { had_state } },
                    );
                    Some(Value::from(gw_id))
                }
                None => None,
            };
            let forwarded = Request { id: forwarded_id, method: "gameResync".into(), ..request };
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
            shared.login_gen.fetch_add(1, Ordering::Relaxed);
            shared.identified.send_replace(true);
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
        tokio::spawn(async move {
            answer(&app, &shared, route, &to_java, &send_client, text, request, login_tracked).await
        });
    } else {
        answer(app, shared, route, to_java, send_client, text, request, login_tracked).await;
    }
}

/// A hosted game call's reply: now, an error, or the host's answer to come (or why not)
enum HostReply {
    Now(Value),
    Error(i64, String),
    Later(tokio::sync::oneshot::Receiver<Result<Value, String>>),
}

async fn recv_mpsc_async<T>(rx: std::sync::mpsc::Receiver<T>) -> Option<T> {
    loop {
        match rx.try_recv() {
            Ok(val) => return Some(val),
            Err(std::sync::mpsc::TryRecvError::Empty) => {
                tokio::time::sleep(std::time::Duration::from_millis(10)).await;
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => return None,
        }
    }
}

fn can_spectate_or_inspect(app: &App, hosted: &crate::host::Hosted, game_id: &str, caller: &Caller) -> bool {
    let Some(user) = caller.user.as_deref() else {
        return false;
    };
    if caller.admin || hosted.seat_of(Some(user)).is_some() {
        return true;
    }
    match app.lobby.as_ref().and_then(|l| l.table_for_game(game_id)) {
        Some(t) => {
            let is_privileged = t.owner.eq_ignore_ascii_case(user)
                || t.seats.iter().any(|s| s.player_name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(user)))
                || t.watchers.iter().any(|w| w.eq_ignore_ascii_case(user));
            is_privileged
                || (hosted.spectators_allowed()
                    && !hosted.password_protected()
                    && t.options.get("spectatorsAllowed").and_then(Value::as_bool).unwrap_or(true)
                    && t.password.is_empty())
        }
        None => hosted.spectators_allowed() && !hosted.password_protected(),
    }
}

/// A call about a game the Rust host plays: passed to the host as its user's seat's, and its reply. None: not such a
/// call.
async fn hosted_call(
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
        let caller = identified_caller(shared).await;
        let Some(user) = caller.user.as_deref() else {
            return Some(Now(Value::Bool(false)));
        };
        if method == "chatSendMessage" {
            let Some(hosted) = app.hosts.get(&game_id) else {
                return Some(Now(Value::Bool(false)));
            };
            if !hosted.is_participant(user) {
                return Some(Now(Value::Bool(false)));
            }
            if app.config.java_url.is_none() && app.sessions.is_muted(user) {
                return Some(Now(Value::Bool(false)));
            }
            let message = request.params.get(2).and_then(Value::as_str).unwrap_or("");
            if message.chars().count() > MAX_CHAT_MESSAGE_CHARS {
                return Some(Now(Value::Bool(false)));
            }
            if !message.trim().is_empty() {
                hosted.say(crate::host::talk(chat, user, message));
            }
        }
        return Some(Now(Value::Bool(true)));
    }
    let at = crate::host::game_param(method)?;
    let game_id = request.params.get(at).and_then(Value::as_str)?;
    let hosted = app.hosts.get(game_id)?;
    let caller = identified_caller(shared).await;
    let connection = caller.connection;
    match method {
        // a spectator: the game is the host's, so Java has no game to watch (`GameManager.watchGame`)
        "gameWatchStart" => {
            let Some(user) = caller.user.as_deref() else { return Some(Now(Value::Bool(false))) };
            if !can_spectate_or_inspect(app, &hosted, game_id, &caller) {
                return Some(Now(Value::Bool(false)));
            }
            let subscriber = crate::host::Subscriber { connection, events: shared.host_events.clone() };
            return Some(Now(Value::Bool(hosted.watch(game_id, subscriber, user.to_string()))));
        }
        "gameWatchStop" => {
            hosted.unwatch(connection);
            shared.states.lock().unwrap().forget(game_id);
            return Some(Now(Value::Bool(true)));
        }
        "gameWatchers" => {
            if caller.user.is_none() {
                return Some(HostReply::Error(
                    playmat_protocol::jsonrpc::NOT_AUTHORIZED,
                    "Not connected. Log in first".into(),
                ));
            }
            if !can_spectate_or_inspect(app, &hosted, game_id, &caller) {
                return Some(HostReply::Error(
                    playmat_protocol::jsonrpc::NOT_AUTHORIZED,
                    "Not allowed to view this game".into(),
                ));
            }
            return Some(Now(json!(hosted.watcher_names())));
        }
        "chatFindByGame" => {
            if caller.user.is_none() {
                return Some(HostReply::Error(
                    playmat_protocol::jsonrpc::NOT_AUTHORIZED,
                    "Not connected. Log in first".into(),
                ));
            }
            if !can_spectate_or_inspect(app, &hosted, game_id, &caller) {
                return Some(HostReply::Error(
                    playmat_protocol::jsonrpc::NOT_AUTHORIZED,
                    "Not allowed to view this game".into(),
                ));
            }
            return Some(Now(Value::from(hosted.chat_id.clone())));
        }
        _ => {}
    }
    // the rest are a player's: require an authenticated user matched to a human seat
    let Some(user) = caller.user.as_deref() else {
        return Some(Now(Value::Bool(false)));
    };
    let Some(seat) = hosted.seat_of(Some(user)) else {
        // not a player of the game: nothing of theirs to send it
        return Some(Now(Value::Bool(false)));
    };
    match method {
        "gameJoin" => {
            // this connection gets the seat's callbacks from now on, as do the player's other tabs
            hosted.subscribe(seat, crate::host::Subscriber { connection, events: shared.host_events.clone() });
        }
        "gameAdvise" => {
            let Some(guard) = hosted.try_begin_assist() else {
                return Some(HostReply::Error(-32003, "Another advice or practice request is already running.".into()));
            };
            let skill = request.params.get(2).and_then(Value::as_u64).unwrap_or(6) as u32;
            let (tx, rx) = std::sync::mpsc::channel();
            let (out, answer) = tokio::sync::oneshot::channel();
            hosted.call(seat, playmat_host::Call::Advise(skill.clamp(1, 10), tx));
            // a Career game's hint (its advice says how many are left) is counted by Java at once
            let java_url = app.config.java_url.clone();
            let game_id_owned = game_id.to_string();
            let token = hosted.token().to_string();
            tokio::spawn(async move {
                let _guard = guard;
                if let Ok(Some(advice)) =
                    tokio::time::timeout(std::time::Duration::from_secs(30), recv_mpsc_async(rx)).await
                {
                    if advice.get("hintsLeft").is_some() {
                        tokio::spawn(crate::host::assisted(java_url, game_id_owned, token, "hint"));
                    }
                    let _ = out.send(Ok(advice));
                }
            });
            return Some(HostReply::Later(answer));
        }
        "gamePractice" => {
            let Some(guard) = hosted.try_begin_assist() else {
                return Some(HostReply::Error(-32003, "Another advice or practice request is already running.".into()));
            };
            let p = |i: usize| request.params.get(i).cloned().unwrap_or(Value::Null);
            let tool = p(2).as_str().unwrap_or("").to_string();
            let card = p(3).as_str().map(str::to_string);
            let amount = p(4).as_i64().unwrap_or(1) as i32;
            let (tx, rx) = std::sync::mpsc::channel();
            let (out, answer) = tokio::sync::oneshot::channel();
            hosted.call(seat, playmat_host::Call::Practice(tool, card, amount, Some(tx)));
            tokio::spawn(async move {
                let _guard = guard;
                if let Ok(Some(problem)) =
                    tokio::time::timeout(std::time::Duration::from_secs(30), recv_mpsc_async(rx)).await
                {
                    let _ = out.send(if problem.is_empty() { Ok(Value::Bool(true)) } else { Err(problem) });
                }
            });
            return Some(HostReply::Later(answer));
        }
        "aiEvalReply" => {
            if let Some(owner) = hosted.local_ai_owner() {
                if !user.eq_ignore_ascii_case(owner) {
                    return Some(Now(Value::Bool(false)));
                }
            }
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
#[allow(clippy::too_many_arguments)]
async fn answer(
    app: &App,
    shared: &Shared,
    route: Route,
    to_java: &mpsc::UnboundedSender<Frame>,
    send_client: &impl Fn(String) -> bool,
    text: String,
    request: Request,
    login_tracked: bool,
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
            if request.method == "connectSetUserData" && outcome == Outcome::Result(Value::Bool(true)) {
                if let (Some(user), Some(data)) = (caller.user.as_deref(), request.params.get(2)) {
                    app.hosts.change_settings(user, data);
                }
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
            let out_text = if login_tracked {
                text
            } else if let Some(orig_id) = &request.id {
                let gw_id = next_gw_id(shared);
                shared.pending.lock().unwrap().insert(
                    id_key(&Value::from(gw_id.as_str())),
                    PendingEntry {
                        orig_id: Some(orig_id.clone()),
                        kind: Pending::Shadow { method: request.method.clone(), rust },
                    },
                );
                Request { id: Some(Value::from(gw_id)), ..request }.to_text()
            } else {
                text
            };
            let _ = to_java.send(Frame::text(Bytes::from(out_text)));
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::host::Hosts;
    use playmat_platform::event::EventManager;
    use playmat_platform::lobby::LobbyManager;
    use playmat_platform::session::{ServerConfig, SessionManager};
    use playmat_platform::Platform;
    use playmat_protocol::routes::RouteTable;
    use std::sync::atomic::AtomicBool;

    async fn make_app(java_url: Option<&str>, rust_host: bool) -> Arc<App> {
        let sessions = SessionManager::in_memory(ServerConfig::default()).await.unwrap();
        let events = EventManager::new();
        let lobby = LobbyManager::in_memory(sessions.clone(), events.clone()).await.unwrap();
        let platform =
            Platform::with_services(None, None, None, events, Some(sessions.clone()), Some(lobby.clone()), None, None);
        Arc::new(App {
            config: Config {
                listen: "127.0.0.1:0".parse().unwrap(),
                java_url: java_url.map(|u| u.parse().unwrap()),
                trusted_proxies: vec![],
                state_diffs: false,
                max_outgoing_bytes: 1024 * 1024,
                max_message_bytes: 1024 * 1024,
                routes: RouteTable::default(),
                shadow_users: None,
                rust_host,
                allowed_origins: vec![],
                strip_header_domain: false,
            },
            metrics: Metrics::default(),
            handlers: platform,
            sessions,
            lobby: Some(lobby),
            accounts: AtomicBool::new(false),
            hosts: Arc::new(Hosts::new(rust_host)),
            totals: None,
        })
    }

    fn make_shared(user: Option<&str>, connection: u64) -> Arc<Shared> {
        let (host_events, _host_rx) = mpsc::unbounded_channel();
        Arc::new(Shared {
            caller: Mutex::new(Caller {
                ip: "127.0.0.1".into(),
                connection,
                user: user.map(str::to_string),
                ..Caller::default()
            }),
            identified: tokio::sync::watch::Sender::new(true),
            login_gen: AtomicU64::new(0),
            next_gw_id: AtomicU64::new(1),
            states: Mutex::new(GameStates::new()),
            pending: Mutex::new(HashMap::new()),
            queued_bytes: AtomicUsize::new(0),
            limit: Mutex::new(RateLimit::new()),
            host_events,
        })
    }

    #[tokio::test]
    async fn internal_host_callbacks_are_blocked_even_when_rust_host_is_disabled() {
        let app = make_app(Some("ws://127.0.0.1:9999/ws"), false).await;
        let shared = make_shared(Some("Alice"), 1);
        let (to_java, mut java_rx) = mpsc::unbounded_channel();
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let send_client = {
            let sent = sent.clone();
            move |s: String| {
                sent.lock().unwrap().push(serde_json::from_str(&s).unwrap());
                true
            }
        };

        for method in ["hostGameEnded", "hostGameTurn", "hostGameAssisted"] {
            let req = Request { id: Some(json!(1)), method: method.into(), params: vec![json!("g1")] };
            let text = req.to_text();
            handle_request(&app, &shared, 0, &to_java, &send_client, text, req).await;
        }
        assert!(java_rx.try_recv().is_err(), "internal callbacks must never be forwarded");
        let replies = sent.lock().unwrap();
        assert_eq!(replies.len(), 3);
        for r in replies.iter() {
            assert_eq!(r["error"]["code"], -32601);
        }
    }

    #[tokio::test]
    async fn proxy_mode_prevents_jsonrpc_id_collisions_with_pending_login_and_gw_prefix() {
        let app = make_app(Some("ws://127.0.0.1:9999/ws"), false).await;
        let shared = make_shared(None, 1);
        let (to_java, mut java_rx) = mpsc::unbounded_channel();
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let send_client = {
            let sent = sent.clone();
            move |s: String| {
                sent.lock().unwrap().push(serde_json::from_str(&s).unwrap());
                true
            }
        };

        // Reserved "gw:" prefix is rejected
        let bad = Request { id: Some(json!("gw:whoami")), method: "serverInfo".into(), params: vec![] };
        handle_request(&app, &shared, 0, &to_java, &send_client, bad.to_text(), bad).await;
        assert!(java_rx.try_recv().is_err());
        assert_eq!(sent.lock().unwrap().pop().unwrap()["error"]["code"], -32600);

        // Login request with client id=1 is rewritten to a unique gw:<n> upstream id
        let login = Request {
            id: Some(json!(1)),
            method: "connectUser".into(),
            params: vec![json!("Alice"), json!(""), json!("s1")],
        };
        handle_request(&app, &shared, 0, &to_java, &send_client, login.to_text(), login).await;
        let forwarded: Value = serde_json::from_str(java_rx.try_recv().unwrap().as_str()).unwrap();
        let upstream_id = forwarded["id"].as_str().unwrap().to_string();
        assert!(upstream_id.starts_with("gw:"));

        // A spoofed/earlier reply carrying raw client id=1 does NOT trigger Pending::Login
        assert!(on_java_text(
            &app,
            &shared,
            &to_java,
            &send_client,
            json!({"jsonrpc": "2.0", "id": 1, "result": true}).to_string()
        ));
        assert!(*shared.identified.borrow(), "raw id=1 reply must not start login identification");
        assert_eq!(shared.pending.lock().unwrap().len(), 1);

        // Real reply carrying upstream gw:<n> matches Pending::Login and restores client id=1
        assert!(on_java_text(
            &app,
            &shared,
            &to_java,
            &send_client,
            json!({"jsonrpc": "2.0", "id": upstream_id, "result": true}).to_string()
        ));
        assert!(!*shared.identified.borrow(), "real login reply should wait for sessionUserName");
        let last = sent.lock().unwrap().pop().unwrap();
        assert_eq!(last["id"], 1);
        assert_eq!(last["result"], true);
    }

    #[tokio::test]
    async fn hosted_calls_require_auth_participant_spectators_allowed_and_chat_limits() {
        let app = make_app(None, true).await;
        let seats = vec![
            crate::host::SeatInfo { player_id: "p1".into(), name: "Alice".into(), human: true },
            crate::host::SeatInfo { player_id: "p2".into(), name: "Bot".into(), human: false },
        ];
        let (_hosted, calls_rx) = crate::host::insert_test_hosted(&app.hosts, "g1", "c1", seats, false, false);
        let noop = |_: String| true;

        // Unauthenticated caller cannot forfeit solo hosted game or fetch chat/watchers
        let anon = make_shared(None, 10);
        let quit = Request { id: Some(json!(1)), method: "matchQuit".into(), params: vec![json!("g1")] };
        assert!(matches!(hosted_call(&app, &anon, &noop, &quit).await, Some(HostReply::Now(Value::Bool(false)))));
        assert!(calls_rx.try_recv().is_err(), "unauthenticated caller must not reach host");

        let chat_find = Request { id: Some(json!(2)), method: "chatFindByGame".into(), params: vec![json!("g1")] };
        assert!(matches!(hosted_call(&app, &anon, &noop, &chat_find).await, Some(HostReply::Error(-32001, _))));

        let watchers = Request { id: Some(json!(3)), method: "gameWatchers".into(), params: vec![json!("g1")] };
        assert!(matches!(hosted_call(&app, &anon, &noop, &watchers).await, Some(HostReply::Error(-32001, _))));

        // spectatorsAllowed=false blocks gameWatchStart
        let eve = make_shared(Some("Eve"), 11);
        let watch = Request { id: Some(json!(4)), method: "gameWatchStart".into(), params: vec![json!("g1")] };
        assert!(matches!(hosted_call(&app, &eve, &noop, &watch).await, Some(HostReply::Now(Value::Bool(false)))));

        // Non-participant cannot send chat messages to the game
        let eve_chat = Request {
            id: Some(json!(5)),
            method: "chatSendMessage".into(),
            params: vec![json!("c1"), json!("Eve"), json!("hi")],
        };
        assert!(matches!(hosted_call(&app, &eve, &noop, &eve_chat).await, Some(HostReply::Now(Value::Bool(false)))));

        // Seated player chat rejects >500 char message, accepts valid message
        let alice = make_shared(Some("Alice"), 12);
        let too_long = "x".repeat(MAX_CHAT_MESSAGE_CHARS + 1);
        let long_chat = Request {
            id: Some(json!(6)),
            method: "chatSendMessage".into(),
            params: vec![json!("c1"), json!("Alice"), json!(too_long)],
        };
        assert!(matches!(hosted_call(&app, &alice, &noop, &long_chat).await, Some(HostReply::Now(Value::Bool(false)))));
        let ok_chat = Request {
            id: Some(json!(7)),
            method: "chatSendMessage".into(),
            params: vec![json!("c1"), json!("Alice"), json!("glhf")],
        };
        assert!(matches!(hosted_call(&app, &alice, &noop, &ok_chat).await, Some(HostReply::Now(Value::Bool(true)))));

        // Muted player cannot send chat messages in standalone mode
        app.sessions.set_muted("Alice", 60).await;
        assert!(matches!(hosted_call(&app, &alice, &noop, &ok_chat).await, Some(HostReply::Now(Value::Bool(false)))));

        // Authenticated caller can look up chatFindByGame and gameWatchers
        assert!(
            matches!(hosted_call(&app, &alice, &noop, &chat_find).await, Some(HostReply::Now(Value::String(c))) if c == "c1")
        );
        assert!(matches!(hosted_call(&app, &alice, &noop, &watchers).await, Some(HostReply::Now(Value::Array(_)))));

        // Passworded table blocks direct gameWatchStart for unprivileged users even when spectatorsAllowed=true
        let lobby = app.lobby.as_ref().unwrap();
        let (alice_tx, mut alice_rx) = mpsc::unbounded_channel();
        app.sessions.register_connection(12, "127.0.0.1", alice_tx);
        let alice_caller =
            Caller { user: Some("Alice".into()), ip: "127.0.0.1".into(), connection: 12, ..Caller::default() };
        app.sessions
            .call(
                &alice_caller,
                &Request {
                    id: Some(json!(10)),
                    method: "connectUser".into(),
                    params: vec![json!("Alice"), json!(""), json!("s12")],
                },
            )
            .await;
        let Outcome::Result(tv) = lobby
            .call(
                &alice_caller,
                &Request {
                    id: Some(json!(11)),
                    method: "roomCreateTable".into(),
                    params: vec![
                        json!("s12"),
                        json!(playmat_platform::lobby::MAIN_ROOM_ID),
                        json!({"name": "PW Watch", "password": "secret", "spectatorsAllowed": true}),
                    ],
                },
            )
            .await
        else {
            panic!("expected table view");
        };
        let tid = tv["tableId"].as_str().unwrap().to_string();
        for (name, pt) in [("Alice", "HUMAN"), ("Bot", "COMPUTER_MAD")] {
            lobby
                .call(
                    &alice_caller,
                    &Request {
                        id: Some(json!(12)),
                        method: "roomJoinTable".into(),
                        params: vec![
                            json!("s12"),
                            json!(playmat_platform::lobby::MAIN_ROOM_ID),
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
                &alice_caller,
                &Request {
                    id: Some(json!(13)),
                    method: "matchStart".into(),
                    params: vec![json!("s12"), json!(playmat_platform::lobby::MAIN_ROOM_ID), json!(tid)],
                },
            )
            .await;
        let playmat_platform::session::PushEvent::Event(host_evt) = alice_rx.try_recv().unwrap() else {
            panic!("expected HOST_GAME");
        };
        let pw_gid = host_evt["objectId"].as_str().unwrap().to_string();
        let pw_seats = vec![
            crate::host::SeatInfo { player_id: "p1".into(), name: "Alice".into(), human: true },
            crate::host::SeatInfo { player_id: "p2".into(), name: "Bot".into(), human: false },
        ];
        let (_pw_hosted, _pw_rx) = crate::host::insert_test_hosted(&app.hosts, &pw_gid, "c-pw", pw_seats, false, true);
        let pw_watch = Request { id: Some(json!(14)), method: "gameWatchStart".into(), params: vec![json!(pw_gid)] };
        assert!(matches!(hosted_call(&app, &eve, &noop, &pw_watch).await, Some(HostReply::Now(Value::Bool(false)))));
        assert!(matches!(hosted_call(&app, &alice, &noop, &pw_watch).await, Some(HostReply::Now(Value::Bool(true)))));
    }

    #[tokio::test]
    async fn password_protected_without_table_and_local_ai_owner_and_assist_concurrency() {
        let app = make_app(None, true).await;
        let seats = vec![
            crate::host::SeatInfo { player_id: "p1".into(), name: "Alice".into(), human: true },
            crate::host::SeatInfo { player_id: "p2".into(), name: "Bob".into(), human: true },
        ];
        let (hosted, _rx) = crate::host::insert_test_hosted_full(
            &app.hosts,
            "g-priv",
            "c-priv",
            seats,
            false,
            true,
            true,
            Some("Alice".into()),
        );
        let noop = |_: String| true;
        let eve = make_shared(Some("Eve"), 20);
        let alice = make_shared(Some("Alice"), 21);
        let bob = make_shared(Some("Bob"), 22);

        // No lobby table present: password_protected=true denies unprivileged Eve on watch/watchers/chatFind
        let watch = Request { id: Some(json!(1)), method: "gameWatchStart".into(), params: vec![json!("g-priv")] };
        let watchers = Request { id: Some(json!(2)), method: "gameWatchers".into(), params: vec![json!("g-priv")] };
        let chat_find = Request { id: Some(json!(3)), method: "chatFindByGame".into(), params: vec![json!("g-priv")] };
        assert!(matches!(hosted_call(&app, &eve, &noop, &watch).await, Some(HostReply::Now(Value::Bool(false)))));
        assert!(matches!(hosted_call(&app, &eve, &noop, &watchers).await, Some(HostReply::Error(-32001, _))));
        assert!(matches!(hosted_call(&app, &eve, &noop, &chat_find).await, Some(HostReply::Error(-32001, _))));
        assert!(matches!(hosted_call(&app, &alice, &noop, &watchers).await, Some(HostReply::Now(Value::Array(_)))));
        assert!(matches!(hosted_call(&app, &alice, &noop, &chat_find).await, Some(HostReply::Now(Value::String(_)))));

        // local_ai_owner restricts aiEvalReply to Alice (Bob is seated but not owner)
        let eval_req = Request {
            id: Some(json!(4)),
            method: "aiEvalReply".into(),
            params: vec![json!("g-priv"), json!(1), json!({})],
        };
        assert!(matches!(hosted_call(&app, &bob, &noop, &eval_req).await, Some(HostReply::Now(Value::Bool(false)))));

        // Concurrent gameAdvise / gamePractice rejected while an assist slot is held
        let _guard = hosted.try_begin_assist().unwrap();
        let advise = Request { id: Some(json!(5)), method: "gameAdvise".into(), params: vec![json!("g-priv")] };
        assert!(matches!(hosted_call(&app, &alice, &noop, &advise).await, Some(HostReply::Error(-32003, _))));
        let practice = Request {
            id: Some(json!(6)),
            method: "gamePractice".into(),
            params: vec![json!("g-priv"), json!(""), json!("draw")],
        };
        assert!(matches!(hosted_call(&app, &alice, &noop, &practice).await, Some(HostReply::Error(-32003, _))));
    }

    #[tokio::test]
    async fn rate_limit_runs_before_parse_and_header_helpers() {
        let app = make_app(Some("ws://127.0.0.1:9999/ws"), false).await;
        let shared = make_shared(None, 30);
        {
            let mut limit = shared.limit.lock().unwrap();
            limit.tokens = 0.0;
            limit.refilled = std::time::Instant::now();
        }
        let (to_java, mut java_rx) = mpsc::unbounded_channel();
        let sent = Arc::new(Mutex::new(Vec::<Value>::new()));
        let send_client = {
            let sent = sent.clone();
            move |s: String| {
                sent.lock().unwrap().push(serde_json::from_str(&s).unwrap());
                true
            }
        };
        assert!(on_client_text(&app, &shared, 0, &to_java, &send_client, "{not json".into()).await);
        assert!(java_rx.try_recv().is_err(), "malformed frame must be rate-limited before forwarding");
        assert_eq!(sent.lock().unwrap().pop().unwrap()["error"]["code"], -32003);

        let mut headers = HeaderMap::new();
        headers.append("x-forwarded-for", "203.0.113.1".parse().unwrap());
        headers.append("x-forwarded-for", "198.51.100.2".parse().unwrap());
        assert_eq!(join_forwarded_for(&headers).as_deref(), Some("203.0.113.1, 198.51.100.2"));

        headers.insert("remote-user", "alice@example.com".parse().unwrap());
        assert_eq!(extract_signed_on(&headers, Some("remote-user"), false).as_deref(), Some("alice@example.com"));
        assert_eq!(extract_signed_on(&headers, Some("remote-user"), true).as_deref(), Some("alice"));
        headers.insert("remote-user", "@example.com".parse().unwrap());
        assert_eq!(extract_signed_on(&headers, Some("remote-user"), true), None);
    }
}
