//! Playmat gateway (Rust migration phase 1, docs/RustMigration.md): owns the browser's WebSocket, passes each call
//! to the Java bridge or to a Rust handler by the routing table, and makes the game-state patches.
//!
//! HTTP on the same port: any path upgrades to the game connection (Caddy sends `/ws*` here); `GET /healthz` says
//! whether the Java bridge answers; `GET /metrics` gives the counters in Prometheus text format; `GET /totals` the
//! counters kept across restarts, by day (`XMAGE_GATEWAY_TOTALS`, `totals.rs`).

mod config;
mod connection;
mod host;
mod metrics;
mod net;
mod states;
mod totals;
mod webhooks;

use axum::extract::{ConnectInfo, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::Router;
use config::Config;
use metrics::Metrics;
use playmat_protocol::handlers::Handlers;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tracing::{error, info, warn};
use yawc::{IncomingUpgrade, Options};

pub struct App {
    pub config: Config,
    pub metrics: Metrics,
    pub handlers: Arc<dyn Handlers>,
    /// Rust session hub, auth, settings, and webhooks (Stage 3A)
    pub sessions: Arc<playmat_platform::session::SessionManager>,
    /// Rust lobby manager (Stage 3B), for live game counts on /healthz
    pub lobby: Option<Arc<playmat_platform::lobby::LobbyManager>>,
    /// the server has accounts on (serverInfo.accounts), so a logged in user is signed in to one
    pub accounts: AtomicBool,
    /// the games the Rust host plays (`XMAGE_RUST_HOST`)
    pub hosts: Arc<host::Hosts>,
    /// the counters kept across restarts (`XMAGE_GATEWAY_TOTALS`, a file), when set
    pub totals: Option<(std::path::PathBuf, std::sync::Mutex<totals::Totals>)>,
}

impl App {
    /// Keeps a shadow difference beside the totals (`differences.log` in their folder), so a week of shadow can be
    /// read back after the restarts that clear the server log; the file starts again past 2 MB (the old one is kept
    /// as `differences.log.1`)
    pub fn note_difference(&self, method: &str, difference: &str) {
        let Some((path, _)) = &self.totals else { return };
        let file = path.with_file_name("differences.log");
        totals::append_capped(&file, &format!("{} {method} {difference}\n", totals::now()), 2 << 20);
    }

    /// Writes the kept counters to their file, with what grew since the last write in today's bucket
    fn save_totals(&self) {
        let Some((path, totals)) = &self.totals else { return };
        let mut counts = totals::Counts::default();
        self.metrics.counts(&mut counts);
        self.hosts.counts(&mut counts);
        let mut totals = totals.lock().unwrap();
        totals.update(counts, totals::now());
        if let Err(e) = totals.save(path) {
            warn!("Can't write the totals to {}: {e}", path.display());
        }
    }
}

#[tokio::main]
async fn main() {
    // `playmat-gateway health`: for container health checks (exit 0 when /healthz says ok)
    if std::env::args().nth(1).as_deref() == Some("health") {
        std::process::exit(health_check().await);
    }
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("XMAGE_GATEWAY_LOG").unwrap_or_else(|_| "info".into()),
        )
        .init();
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(problem) => {
            error!("{problem}");
            std::process::exit(2);
        }
    };
    // the platform service's calls (phase 2 & stage 3); which of them Rust answers is the routing table's choice
    let sessions = playmat_platform::session::SessionManager::from_env().await;
    let accounts_enabled = sessions.accounts_enabled();
    let events = playmat_platform::event::EventManager::new();
    let db_dir =
        std::env::var("XMAGE_PLATFORM_DB_DIR").ok().filter(|v| !v.trim().is_empty()).map(std::path::PathBuf::from);
    let lobby = playmat_platform::lobby::LobbyManager::open_dir(db_dir.as_deref(), sessions.clone(), events.clone())
        .await
        .expect("lobby manager");
    let games = playmat_platform::game_api::GameManager::from_env(sessions.clone(), lobby.clone());
    let solo = playmat_platform::solo::SoloManager::open(
        db_dir.as_ref().map(|d| d.join("solo.db")).as_deref(),
        db_dir.as_ref().map(|d| d.join("content_packs")).unwrap_or_else(|| std::path::PathBuf::from("content_packs")),
        sessions.clone(),
        lobby.clone(),
        games.clone(),
        config.java_url.is_some(),
    )
    .await
    .expect("solo manager");
    let ladder = playmat_platform::ladder::LadderManager::open(
        db_dir.as_ref().map(|d| d.join("ladder.db")).as_deref(),
        sessions.clone(),
        lobby.clone(),
        solo.clone(),
    )
    .await
    .expect("ladder manager");
    let career_modes = playmat_platform::career_modes::CareerModesManager::open(
        db_dir.as_ref().map(|d| d.join("career.db")).as_deref(),
        sessions.clone(),
    )
    .await
    .expect("career modes manager");
    career_modes.set_lobby(lobby.clone());
    career_modes.set_solo_pool(solo.pool().clone());
    ladder.set_career(career_modes.pool().clone());
    ladder.set_solo_db_path(db_dir.as_ref().map(|d| d.join("solo.db")));
    tokio::spawn(ladder.clone().run_queue_worker());
    sessions.set_career(career_modes.pool().clone());
    let admin_live = playmat_platform::admin_live::AdminLiveManager::new(sessions.clone(), lobby.clone());
    {
        let content = career_modes.content();
        let mut deck_names = Vec::new();
        for deck in content.decks.values() {
            for entry in playmat_platform::lobby::warm_from_decks([deck]) {
                if let Some(name) = entry.get("name").and_then(serde_json::Value::as_str) {
                    deck_names.push(name.to_string());
                }
            }
        }
        for name in content.starter_cards.keys() {
            deck_names.push(name.clone());
        }
        let all_names: Vec<String> = playmat_engine::cards().names().map(str::to_string).collect();
        let warmer = admin_live.image_warmer();
        warmer.set_sources(deck_names, all_names);
        warmer.start_scheduler();
    }
    let lobby_for_app = lobby.clone();
    let games_replays_dir = games.replays_dir().to_path_buf();
    let replays_off = std::env::var("XMAGE_REPLAYS")
        .is_ok_and(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "false" | "0" | "off" | "no"));
    let standalone_replays = (config.java_url.is_none() && !replays_off).then_some(games_replays_dir);
    let platform = playmat_platform::Platform::with_all_services(
        app_catalog(),
        app_decks().await,
        app_admin().await,
        events,
        Some(sessions.clone()),
        Some(lobby),
        Some(games),
        Some(solo),
        Some(ladder),
        Some(career_modes),
        Some(admin_live),
    );
    platform.set_engine_cards(Arc::new(playmat_engine::cards().names().map(str::to_string).collect()));
    platform.load_catalog().await;
    tokio::spawn(platform.clone().watch());
    let hosts =
        Arc::new(host::Hosts::with_platform(config.rust_host, platform.clone()).with_replays(standalone_replays));
    platform.set_host_runtime(hosts.clone());
    let counters = Metrics::default();
    let totals = std::env::var_os("XMAGE_GATEWAY_TOTALS").filter(|v| !v.is_empty()).map(|path| {
        let path = std::path::PathBuf::from(path);
        let totals = totals::Totals::load(&path);
        counters.restore(&totals.total);
        hosts.restore(&totals.total);
        info!("Counters kept in {} (since {})", path.display(), totals::day(totals.since));
        (path, std::sync::Mutex::new(totals))
    });
    let app = Arc::new(App {
        hosts,
        config,
        metrics: counters,
        handlers: platform.clone(),
        sessions,
        lobby: Some(lobby_for_app),
        accounts: AtomicBool::new(accounts_enabled),
        totals,
    });
    if app.totals.is_some() {
        let app = app.clone();
        tokio::spawn(async move {
            let mut every = tokio::time::interval(Duration::from_secs(30));
            loop {
                every.tick().await;
                let app = app.clone();
                let _ = tokio::task::spawn_blocking(move || app.save_totals()).await;
            }
        });
    }
    connection::log_start(&app);
    if app.config.java_url.is_some() {
        tokio::spawn(watch_server_info(app.clone()));
    }
    // who pays finished games (XMAGE_ROUTE_CAREERPAYOUTS, docs/rust/Payouts.md)
    let payouts = match app.config.routes.event_route("CareerPayouts") {
        playmat_protocol::routes::Route::Java => playmat_platform::payouts::PayoutRoute::Java,
        playmat_protocol::routes::Route::Shadow => playmat_platform::payouts::PayoutRoute::Shadow,
        playmat_protocol::routes::Route::Rust => playmat_platform::payouts::PayoutRoute::Rust,
    };
    if payouts != playmat_platform::payouts::PayoutRoute::Java {
        let reporter = app.clone();
        let report = Arc::new(move |method: &str, same: bool| reporter.metrics.shadow(method, same));
        tokio::spawn(platform.clone().pay_careers(payouts, app.config.shadow_users.clone(), report));
    }

    let router = build_router(app.clone());
    let listener = match tokio::net::TcpListener::bind(app.config.listen).await {
        Ok(listener) => listener,
        Err(e) => {
            error!("Can't listen on {}: {e}", app.config.listen);
            std::process::exit(1);
        }
    };
    let server = axum::serve(listener, router.into_make_service_with_connect_info::<SocketAddr>())
        .with_graceful_shutdown(shutdown());
    if let Err(e) = server.await {
        error!("Server stopped: {e}");
    }
    app.save_totals();
    info!("Stopped; {}", app.metrics.render().lines().filter(|l| !l.starts_with('#')).collect::<Vec<_>>().join(", "));
}

/// `XMAGE_PLATFORM_ADMIN` and `XMAGE_PLATFORM_REPORTS`: the server's db/web_admin.db and db/web_reports.db, for the
/// staff console's calls in Rust, with `XMAGE_OWNER`
async fn app_admin() -> Option<playmat_platform::admin::AdminStores> {
    let set = |name: &str| std::env::var(name).ok().filter(|v| !v.trim().is_empty()).map(std::path::PathBuf::from);
    let admin = set("XMAGE_PLATFORM_ADMIN")?;
    let reports = set("XMAGE_PLATFORM_REPORTS");
    let owner = std::env::var("XMAGE_OWNER").unwrap_or_default();
    match playmat_platform::admin::AdminStores::open(&admin, reports.as_deref(), &owner).await {
        Ok(mut stores) => {
            info!(
                "Staff console: {}{}",
                admin.display(),
                reports.map(|r| format!(", {}", r.display())).unwrap_or_default()
            );
            // `XMAGE_PLATFORM_SUPPORT` and `XMAGE_PLATFORM_ACCOUNTS`: db/support.db and db/authorized_user.db
            if let (Some(support), Some(accounts)) = (set("XMAGE_PLATFORM_SUPPORT"), set("XMAGE_PLATFORM_ACCOUNTS")) {
                match stores.add_support(&support, &accounts).await {
                    Ok(()) => info!("Support: {}, accounts {}", support.display(), accounts.display()),
                    Err(e) => warn!("Support {} can't be opened, support stays with Java: {e}", support.display()),
                }
            }
            // `XMAGE_PLATFORM_CAREER`: db/career.db; `XMAGE_PLATFORM_CAREER_CONTENT`: data/career/ (or resources/career)
            if let Some(career) = set("XMAGE_PLATFORM_CAREER") {
                let content =
                    set("XMAGE_PLATFORM_CAREER_CONTENT").or_else(playmat_platform::career_content::resolve_career_dir);
                // `XMAGE_CAREER_EXPORT`: optional career-views.json written by Java; when absent, views compute in-memory
                if let Some(views) = set("XMAGE_CAREER_EXPORT") {
                    stores.add_career_views(&views);
                }
                match stores.add_career(&career, content.as_deref()).await {
                    Ok(()) => info!(
                        "Career: {}{}",
                        career.display(),
                        content.map(|c| format!(", content {}", c.display())).unwrap_or_default()
                    ),
                    Err(e) => warn!("Career {} can't be opened, Career stays with Java: {e}", career.display()),
                }
            }
            Some(stores)
        }
        Err(e) => {
            warn!("Admin database {} can't be opened, the staff console stays with Java: {e}", admin.display());
            None
        }
    }
}

/// `XMAGE_PLATFORM_DECKS`: the server's db/web_decks.db, for deck sync in Rust
async fn app_decks() -> Option<playmat_platform::decks::DeckStore> {
    let path: std::path::PathBuf = std::env::var("XMAGE_PLATFORM_DECKS").ok().filter(|v| !v.trim().is_empty())?.into();
    match playmat_platform::decks::DeckStore::open(&path).await {
        Ok(store) => {
            info!("Decks: {}", path.display());
            Some(store)
        }
        Err(e) => {
            warn!("Decks {} can't be opened, deck sync stays with Java: {e}", path.display());
            None
        }
    }
}

/// `XMAGE_PLATFORM_CATALOG`: the card catalog the server exports (`-Dxmage.catalog.export`)
fn app_catalog() -> Option<std::path::PathBuf> {
    std::env::var("XMAGE_PLATFORM_CATALOG").ok().filter(|v| !v.trim().is_empty()).map(Into::into)
}

async fn health_check() -> i32 {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listen = std::env::var("XMAGE_GATEWAY_LISTEN").unwrap_or_else(|_| "0.0.0.0:17180".into());
    let port = listen.rsplit(':').next().unwrap_or("17180");
    let check = async {
        let mut stream = tokio::net::TcpStream::connect(format!("127.0.0.1:{port}")).await.ok()?;
        stream.write_all(b"GET /healthz HTTP/1.0\r\n\r\n").await.ok()?;
        let mut head = [0u8; 12];
        stream.read_exact(&mut head).await.ok()?;
        Some(head.ends_with(b"200"))
    };
    match tokio::time::timeout(Duration::from_secs(5), check).await {
        Ok(Some(true)) => 0,
        _ => 1,
    }
}

async fn shutdown() {
    let ctrl_c = tokio::signal::ctrl_c();
    #[cfg(unix)]
    {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("signal");
        tokio::select! {
            _ = ctrl_c => {},
            _ = term.recv() => {},
        }
    }
    #[cfg(not(unix))]
    let _ = ctrl_c.await;
}

async fn upgrade(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
    upgrade: Result<IncomingUpgrade, StatusCode>,
) -> Response {
    let Ok(upgrade) = upgrade else {
        return (StatusCode::BAD_REQUEST, "WebSocket only\n").into_response();
    };
    if !app.config.allowed_origins.is_empty() {
        let mut origins = headers.get_all(axum::http::header::ORIGIN).iter();
        let origin = match (origins.next(), origins.next()) {
            (Some(first), None) => first.to_str().ok(),
            _ => None,
        };
        if !app.config.origin_allowed(origin) {
            warn!("Rejected WebSocket upgrade from {peer}: disallowed origin {:?}", origin);
            return (StatusCode::FORBIDDEN, "Origin not allowed\n").into_response();
        }
    }
    let options = Options::default()
        .with_low_latency_compression()
        .with_limits(app.config.max_message_bytes, app.config.max_message_bytes)
        .with_no_delay();
    let (response, socket) = match upgrade.upgrade(options) {
        Ok(upgrade) => upgrade,
        Err(e) => return (StatusCode::BAD_REQUEST, format!("{e}\n")).into_response(),
    };
    tokio::spawn(async move {
        match socket.await {
            Ok(client) => connection::run(app, client, peer.ip(), headers).await,
            Err(e) => warn!("Handshake with {peer} failed: {e}"),
        }
    });
    response.into_response()
}

pub fn build_router(app: Arc<App>) -> Router {
    Router::new()
        .route("/healthz", get(health))
        .route("/metrics", get(metrics))
        .route("/totals", get(totals_report))
        .route("/maintenance", get(webhooks::maintenance_status).post(webhooks::maintenance_start))
        .route("/maintenance/cancel", post(webhooks::maintenance_cancel))
        .route("/public/support.json", get(webhooks::public_support))
        .route("/hooks/kofi", post(webhooks::kofi_hook))
        .route("/hooks/github-sponsors", post(webhooks::github_sponsors_hook))
        .fallback(upgrade)
        .with_state(app)
}

async fn health(State(app): State<Arc<App>>) -> Response {
    let open = app.metrics.connections_open.load(Ordering::Relaxed);
    let hosted_games = app.hosts.count();
    let lobby_running = app.lobby.as_ref().map(|l| l.game_counts().0).unwrap_or(0);
    let games_running = hosted_games.max(lobby_running);
    let users_online = app.sessions.online_sessions().len();
    let maintenance_at =
        app.sessions.maintenance_plan().map(|m| serde_json::json!(m.starts_at)).unwrap_or(serde_json::Value::Null);
    let mode = if app.config.java_url.is_some() { "gateway" } else { "standalone" };

    let (status_code, ok, status_text, error) = match &app.config.java_url {
        None => (StatusCode::OK, true, "ok", None),
        Some(java_url) => {
            let java = java_url.socket_addrs(|| Some(80)).ok().and_then(|a| a.first().copied());
            let reachable = match java {
                Some(addr) => tokio::time::timeout(Duration::from_secs(2), tokio::net::TcpStream::connect(addr))
                    .await
                    .map(|r| r.is_ok())
                    .unwrap_or(false),
                None => false,
            };
            if reachable {
                (StatusCode::OK, true, "ok", None)
            } else {
                (StatusCode::SERVICE_UNAVAILABLE, false, "error", Some("Java bridge unreachable"))
            }
        }
    };

    let mut payload = serde_json::json!({
        "ok": ok,
        "status": status_text,
        "mode": mode,
        "connections": open,
        "hostedGames": hosted_games,
        "gamesRunning": games_running,
        "usersOnline": users_online,
        "maintenanceAt": maintenance_at,
    });
    if let Some(err) = error {
        payload["error"] = serde_json::json!(err);
    }
    (status_code, [(axum::http::header::CONTENT_TYPE, "application/json")], payload.to_string()).into_response()
}

async fn metrics(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if webhooks::authorize_maintenance(&app, Some(peer), &headers).is_none() {
        return (StatusCode::FORBIDDEN, "forbidden\n").into_response();
    }
    let mut text = app.metrics.render();
    if app.hosts.enabled {
        app.hosts.render(&mut text);
    }
    ([(axum::http::header::CONTENT_TYPE, "text/plain; version=0.0.4")], text).into_response()
}

/// `GET /totals`: the counters kept across restarts, by day, with the last seven days summed
async fn totals_report(
    State(app): State<Arc<App>>,
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    headers: HeaderMap,
) -> Response {
    if webhooks::authorize_maintenance(&app, Some(peer), &headers).is_none() {
        return (StatusCode::FORBIDDEN, "forbidden\n").into_response();
    }
    match &app.totals {
        Some(_) => {
            app.save_totals();
            let (_, totals) = app.totals.as_ref().expect("checked");
            let report = totals.lock().unwrap().report(totals::now());
            ([(axum::http::header::CONTENT_TYPE, "application/json")], report.to_string()).into_response()
        }
        None => (StatusCode::NOT_FOUND, "XMAGE_GATEWAY_TOTALS isn't set\n").into_response(),
    }
}

/// keeps `accounts` in step with the server (it can change with the admin console's settings)
async fn watch_server_info(app: Arc<App>) {
    use futures_util::{SinkExt, StreamExt};
    let Some(java_url) = app.config.java_url.clone() else { return };
    loop {
        let result: anyhow::Result<bool> = async {
            let mut java = yawc::WebSocket::connect(java_url.clone()).with_options(Options::default()).await?;
            java.send(yawc::Frame::text(r#"{"jsonrpc":"2.0","id":1,"method":"serverInfo","params":[]}"#)).await?;
            while let Some(frame) = java.next().await {
                if frame.opcode() == yawc::OpCode::Text {
                    let reply: serde_json::Value = serde_json::from_str(frame.as_str())?;
                    if reply.get("id") == Some(&serde_json::Value::from(1)) {
                        let _ = java.close().await;
                        return Ok(reply["result"]["accounts"].as_bool().unwrap_or(false));
                    }
                }
            }
            anyhow::bail!("no serverInfo reply")
        }
        .await;
        match result {
            Ok(accounts) => {
                if app.accounts.swap(accounts, Ordering::Relaxed) != accounts {
                    info!("Server accounts: {}", if accounts { "on" } else { "off" });
                }
                tokio::time::sleep(Duration::from_secs(60)).await;
            }
            Err(_) => tokio::time::sleep(Duration::from_secs(5)).await,
        }
    }
}
