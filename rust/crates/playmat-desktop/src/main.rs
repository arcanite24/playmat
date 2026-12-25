//! Pure-Rust Playmat desktop launcher (R3 / M5 replacement for `ops/desktop/launcher`).
//!
//! Responsibilities:
//! - Enforces a single running instance via a PID lock file in the platform data directory.
//! - Installs the bundled `catalog.sqlite` into `<data-dir>/cards-db/` when the app build id changes.
//! - Spawns the bundled `playmat-gateway` in standalone mode (`XMAGE_GATEWAY_JAVA_URL=none`).
//! - Serves `Mage.Web.Client/dist` (or bundled `app/web`) on `http://0.0.0.0:17170`, displaying an
//!   auto-reloading startup page until `playmat-gateway`'s `/healthz` responds `200 OK`.
//! - Opens the default browser once ready (unless `--no-browser` or `--headless`).
//! - Shuts down the child process cleanly on Ctrl-C or SIGTERM and removes the lock file.

use anyhow::{Context, Result};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::Router;
use std::env;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::{Component, Path, PathBuf};
use std::process::{self, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::process::{Child, Command};
use tracing::{error, info, warn};

const DEFAULT_WEB_PORT: u16 = 17170;
const DEFAULT_WS_PORT: u16 = 17172;
const HEALTH_WAIT_SECS: u64 = 60;

const STARTING_PAGE: &str = concat!(
    "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\">",
    "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1\">",
    "<meta http-equiv=\"refresh\" content=\"2\"><title>Playmat is starting</title><style>",
    "body{margin:0;min-height:100vh;display:grid;place-items:center;background:#111614;color:#ece6d6;",
    "font:16px/1.5 system-ui,sans-serif;text-align:center}",
    "p{margin:.4em 1em}.s{color:#a59f90;font-size:14px}",
    "i{display:inline-block;width:28px;height:28px;border:3px solid #3a5a51;border-top-color:#f0b13d;",
    "border-radius:50%;animation:r 1s linear infinite}@keyframes r{to{transform:rotate(1turn)}}",
    "</style></head><body><div><i></i><p>Playmat is starting&hellip;</p>",
    "<p class=\"s\">Preparing the local game server. This page opens Playmat automatically when ready.</p>",
    "</div></body></html>"
);

#[derive(Debug, Clone)]
struct Cli {
    web_port: u16,
    ws_port: u16,
    data_dir: Option<PathBuf>,
    web_dir: Option<PathBuf>,
    career_dir: Option<PathBuf>,
    catalog_src: Option<PathBuf>,
    gateway_bin: Option<PathBuf>,
    no_browser: bool,
    headless: bool,
}

impl Default for Cli {
    fn default() -> Self {
        Self {
            web_port: DEFAULT_WEB_PORT,
            ws_port: DEFAULT_WS_PORT,
            data_dir: None,
            web_dir: None,
            career_dir: None,
            catalog_src: None,
            gateway_bin: None,
            no_browser: false,
            headless: false,
        }
    }
}

fn parse_cli(args: impl Iterator<Item = String>) -> Result<Cli> {
    let mut cli = Cli::default();
    let mut it = args;
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--port" => {
                let v = it.next().context("--port requires a port number")?;
                cli.web_port = v.parse().with_context(|| format!("invalid --port '{v}'"))?;
            }
            "--ws-port" => {
                let v = it.next().context("--ws-port requires a port number")?;
                cli.ws_port = v.parse().with_context(|| format!("invalid --ws-port '{v}'"))?;
            }
            "--data-dir" => {
                cli.data_dir = Some(PathBuf::from(it.next().context("--data-dir requires a path")?));
            }
            "--web-dir" => {
                cli.web_dir = Some(PathBuf::from(it.next().context("--web-dir requires a path")?));
            }
            "--career-dir" => {
                cli.career_dir = Some(PathBuf::from(it.next().context("--career-dir requires a path")?));
            }
            "--catalog" => {
                cli.catalog_src = Some(PathBuf::from(it.next().context("--catalog requires a path")?));
            }
            "--gateway" => {
                cli.gateway_bin = Some(PathBuf::from(it.next().context("--gateway requires a path")?));
            }
            "--no-browser" => cli.no_browser = true,
            "--headless" => {
                cli.headless = true;
                cli.no_browser = true;
            }
            "-h" | "--help" => {
                println!(
                    "Usage: playmat-desktop [OPTIONS]\n\
                     \n\
                     Options:\n\
                       --port <u16>        Web client HTTP port (default 17170)\n\
                       --ws-port <u16>     Gateway WebSocket/HTTP port (default 17172)\n\
                       --data-dir <path>   User data directory (default OS app data or PLAYMAT_DATA)\n\
                       --web-dir <path>    Built web client directory (default bundled app/web or Mage.Web.Client/dist)\n\
                       --career-dir <path> Career content directory (default bundled career-content or data/career)\n\
                       --catalog <path>    Prebuilt catalog.sqlite path\n\
                       --gateway <path>    Path to playmat-gateway binary\n\
                       --no-browser        Do not open the browser automatically\n\
                       --headless          Run without opening a browser and stream logs to stderr"
                );
                process::exit(0);
            }
            other => anyhow::bail!("unknown argument: {other}"),
        }
    }
    Ok(cli)
}

fn default_data_dir() -> PathBuf {
    if let Ok(over) = env::var("PLAYMAT_DATA") {
        let trimmed = over.trim();
        if !trimmed.is_empty() {
            return PathBuf::from(trimmed);
        }
    }
    #[cfg(target_os = "windows")]
    {
        if let Ok(local) = env::var("LOCALAPPDATA") {
            return PathBuf::from(local).join("Playmat");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Ok(home) = env::var("HOME") {
            return PathBuf::from(home).join("Library/Application Support/Playmat");
        }
    }
    if let Ok(xdg) = env::var("XDG_DATA_HOME") {
        if !xdg.trim().is_empty() {
            return PathBuf::from(xdg).join("playmat");
        }
    }
    if let Ok(home) = env::var("HOME") {
        return PathBuf::from(home).join(".local/share/playmat");
    }
    PathBuf::from(".playmat-data")
}

struct BundlePaths {
    gateway_bin: PathBuf,
    web_dir: PathBuf,
    career_dir: Option<PathBuf>,
    catalog_src: Option<PathBuf>,
    build_id_file: Option<PathBuf>,
}

fn exe_dir() -> PathBuf {
    env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_else(|| PathBuf::from("."))
}

fn first_existing(candidates: &[PathBuf], expect_dir: bool) -> Option<PathBuf> {
    candidates.iter().find(|p| if expect_dir { p.is_dir() } else { p.is_file() }).cloned()
}

fn resolve_bundle_paths(cli: &Cli) -> Result<BundlePaths> {
    let base = exe_dir();
    let app_root = base.parent().unwrap_or(&base).to_path_buf();
    let gw_name = if cfg!(windows) { "playmat-gateway.exe" } else { "playmat-gateway" };

    let gateway_bin = if let Some(p) = &cli.gateway_bin {
        p.clone()
    } else {
        let candidates = vec![
            base.join(gw_name),
            app_root.join("bin").join(gw_name),
            app_root.join("app/bin").join(gw_name),
            PathBuf::from(gw_name),
        ];
        first_existing(&candidates, false).unwrap_or_else(|| PathBuf::from(gw_name))
    };

    let web_dir = if let Some(p) = &cli.web_dir {
        p.clone()
    } else {
        let candidates = vec![
            base.join("web"),
            app_root.join("web"),
            app_root.join("app/web"),
            app_root.join("Resources/app/web"),
            PathBuf::from("Mage.Web.Client/dist"),
        ];
        first_existing(&candidates, true)
            .context("could not find web client bundle; pass --web-dir <path> or build Mage.Web.Client/dist")?
    };

    let career_dir = cli.career_dir.clone().or_else(|| {
        let candidates = vec![
            base.join("career-content"),
            app_root.join("career-content"),
            app_root.join("app/career-content"),
            app_root.join("Resources/app/career-content"),
            PathBuf::from("data/career"),
        ];
        first_existing(&candidates, true)
    });

    let catalog_src = cli.catalog_src.clone().or_else(|| {
        let candidates = vec![
            base.join("cards-prebuilt/catalog.sqlite"),
            app_root.join("cards-prebuilt/catalog.sqlite"),
            app_root.join("app/cards-prebuilt/catalog.sqlite"),
            app_root.join("Resources/app/cards-prebuilt/catalog.sqlite"),
            PathBuf::from("catalog.sqlite"),
        ];
        first_existing(&candidates, false)
    });

    let build_id_file = first_existing(
        &[
            base.join("BUILD_ID"),
            app_root.join("BUILD_ID"),
            app_root.join("app/BUILD_ID"),
            app_root.join("Resources/app/BUILD_ID"),
            app_root.join("VERSION"),
            app_root.join("app/VERSION"),
        ],
        false,
    );

    Ok(BundlePaths { gateway_bin, web_dir, career_dir, catalog_src, build_id_file })
}

struct InstanceLock {
    path: PathBuf,
}

impl Drop for InstanceLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

fn process_alive(pid: u32) -> bool {
    if pid == 0 {
        return false;
    }
    #[cfg(unix)]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    }
    #[cfg(windows)]
    {
        std::process::Command::new("tasklist")
            .args(["/FI", &format!("PID eq {pid}"), "/NH"])
            .output()
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains(&pid.to_string()))
    }
}

enum LockOutcome {
    Acquired(InstanceLock),
    AlreadyRunning(u32),
}

fn acquire_instance_lock(data_dir: &Path) -> Result<LockOutcome> {
    fs::create_dir_all(data_dir).with_context(|| format!("creating {}", data_dir.display()))?;
    let lock_path = data_dir.join("playmat-desktop.lock");

    for _ in 0..2 {
        match OpenOptions::new().write(true).create_new(true).open(&lock_path) {
            Ok(mut f) => {
                writeln!(f, "{}", process::id())?;
                return Ok(LockOutcome::Acquired(InstanceLock { path: lock_path }));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
                let existing_pid =
                    fs::read_to_string(&lock_path).ok().and_then(|s| s.trim().parse::<u32>().ok()).unwrap_or(0);
                if existing_pid != 0 && existing_pid != process::id() && process_alive(existing_pid) {
                    return Ok(LockOutcome::AlreadyRunning(existing_pid));
                }
                let _ = fs::remove_file(&lock_path);
            }
            Err(e) => return Err(e).with_context(|| format!("creating lock file {}", lock_path.display())),
        }
    }

    anyhow::bail!("could not acquire single-instance lock at {}", lock_path.display())
}

fn install_catalog_if_needed(paths: &BundlePaths, cards_dir: &Path) -> Result<PathBuf> {
    fs::create_dir_all(cards_dir)?;
    let target = cards_dir.join("catalog.sqlite");
    let Some(src) = &paths.catalog_src else {
        return Ok(target);
    };
    let build_id = paths
        .build_id_file
        .as_ref()
        .and_then(|p| fs::read_to_string(p).ok())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| {
            fs::metadata(src).map(|m| format!("len-{}", m.len())).unwrap_or_else(|_| "bundled".to_string())
        });
    let marker = cards_dir.join(".build-id");
    let current = fs::read_to_string(&marker).unwrap_or_default();
    if !target.is_file() || current.trim() != build_id {
        info!("Installing catalog.sqlite into {}", target.display());
        let tmp = cards_dir.join("catalog.sqlite.tmp");
        fs::copy(src, &tmp).with_context(|| format!("copying {} to {}", src.display(), tmp.display()))?;
        fs::rename(&tmp, &target).with_context(|| format!("installing {}", target.display()))?;
        fs::write(&marker, format!("{build_id}\n"))?;
    }
    Ok(target)
}

fn spawn_gateway(
    paths: &BundlePaths,
    data_dir: &Path,
    catalog_path: &Path,
    ws_port: u16,
    headless: bool,
) -> Result<Child> {
    let db_dir = data_dir.join("db");
    let logs_dir = data_dir.join("logs");
    let replays_dir = data_dir.join("saved/replays");
    let host_records_dir = data_dir.join("saved/host-games");
    let totals_path = data_dir.join("saved/gateway-totals.json");
    for d in [&db_dir, &logs_dir, &replays_dir, &host_records_dir] {
        fs::create_dir_all(d)?;
    }

    let mut cmd = Command::new(&paths.gateway_bin);
    cmd.current_dir(data_dir)
        .env("XMAGE_GATEWAY_JAVA_URL", "none")
        .env("XMAGE_GATEWAY_LISTEN", format!("0.0.0.0:{ws_port}"))
        .env("XMAGE_GATEWAY_TRUSTED_PROXIES", "127.0.0.1,::1")
        .env("XMAGE_ROUTE_DEFAULT", "rust")
        .env("XMAGE_RUST_HOST", "on")
        .env("XMAGE_PLATFORM_DB_DIR", &db_dir)
        .env("XMAGE_PLATFORM_CATALOG", catalog_path)
        .env("XMAGE_PLATFORM_DECKS", db_dir.join("web_decks.db"))
        .env("XMAGE_PLATFORM_ADMIN", db_dir.join("web_admin.db"))
        .env("XMAGE_PLATFORM_REPORTS", db_dir.join("web_reports.db"))
        .env("XMAGE_PLATFORM_SUPPORT", db_dir.join("support.db"))
        .env("XMAGE_PLATFORM_ACCOUNTS", db_dir.join("authorized_user.db"))
        .env("XMAGE_PLATFORM_CAREER", db_dir.join("career.db"))
        .env("XMAGE_REPLAYS_DIR", &replays_dir)
        .env("XMAGE_RUST_HOST_REPLAYS", &replays_dir)
        .env("XMAGE_RUST_HOST_RECORDS", &host_records_dir)
        .env("XMAGE_GATEWAY_TOTALS", &totals_path)
        .stdin(Stdio::null());

    if let Some(career) = &paths.career_dir {
        cmd.env("XMAGE_PLATFORM_CAREER_CONTENT", career);
    }

    if headless {
        cmd.stdout(Stdio::inherit()).stderr(Stdio::inherit());
    } else {
        let log_path = logs_dir.join("server.log");
        if log_path.is_file() {
            let _ = fs::rename(&log_path, logs_dir.join("server.previous.log"));
        }
        let log_file = fs::File::create(&log_path).with_context(|| format!("creating {}", log_path.display()))?;
        let log_err = log_file.try_clone()?;
        cmd.stdout(Stdio::from(log_file)).stderr(Stdio::from(log_err));
    }

    let child =
        cmd.spawn().with_context(|| format!("failed to launch playmat-gateway at {}", paths.gateway_bin.display()))?;
    if let Some(pid) = child.id() {
        let _ = fs::write(data_dir.join("server.pid"), format!("{pid}\n"));
    }
    Ok(child)
}

async fn probe_healthz(port: u16) -> bool {
    let addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), port);
    let Ok(Ok(mut stream)) = tokio::time::timeout(Duration::from_secs(2), TcpStream::connect(addr)).await else {
        return false;
    };
    let req = b"GET /healthz HTTP/1.0\r\nHost: 127.0.0.1\r\n\r\n";
    if stream.write_all(req).await.is_err() {
        return false;
    }
    let mut buf = [0u8; 64];
    match tokio::time::timeout(Duration::from_secs(2), stream.read(&mut buf)).await {
        Ok(Ok(n)) if n > 0 => is_http_200(&buf[..n]),
        _ => false,
    }
}

fn is_http_200(bytes: &[u8]) -> bool {
    let line = std::str::from_utf8(bytes).unwrap_or("").lines().next().unwrap_or("");
    line.starts_with("HTTP/1.") && line.contains(" 200")
}

fn open_browser(url: &str) {
    #[cfg(target_os = "macos")]
    let res = std::process::Command::new("open").arg(url).spawn();
    #[cfg(target_os = "windows")]
    let res = std::process::Command::new("cmd").args(["/C", "start", "", url]).spawn();
    #[cfg(all(not(target_os = "macos"), not(target_os = "windows")))]
    let res = std::process::Command::new("xdg-open").arg(url).spawn();

    if let Err(e) = res {
        warn!("Could not open browser for {url}: {e}");
    }
}

struct AppState {
    web_dir: PathBuf,
    ready: Arc<AtomicBool>,
}

async fn desktop_healthz(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    if state.ready.load(Ordering::Acquire) {
        (StatusCode::OK, "ok")
    } else {
        (StatusCode::SERVICE_UNAVAILABLE, "starting")
    }
}

async fn serve_static(State(state): State<Arc<AppState>>, method: Method, uri: Uri, headers: HeaderMap) -> Response {
    if method != Method::GET && method != Method::HEAD {
        return (StatusCode::METHOD_NOT_ALLOWED, "Method not allowed").into_response();
    }

    let raw_path = uri.path();
    let Some(rel) = sanitize_rel_path(raw_path) else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };

    let candidate = state.web_dir.join(&rel);
    let is_file = candidate.is_file();
    let is_html_nav = !is_file || rel == Path::new("index.html");
    let wants_html = headers
        .get(header::ACCEPT)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|a| a.contains("text/html") || a.contains("*/*"));

    if is_html_nav && raw_path != "/index.html" && wants_html && !state.ready.load(Ordering::Acquire) {
        return html_response(STARTING_PAGE.as_bytes().to_vec(), "no-store", method == Method::HEAD);
    }

    let target = if is_file {
        candidate
    } else if rel.extension().is_some() {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    } else {
        state.web_dir.join("index.html")
    };

    let Ok(bytes) = tokio::fs::read(&target).await else {
        return (StatusCode::NOT_FOUND, "Not found").into_response();
    };

    let content_type = mime_for_path(&target);
    let cache_control =
        if raw_path.starts_with("/assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };

    let content_len = bytes.len();
    let mut resp = if method == Method::HEAD {
        Response::new(axum::body::Body::empty())
    } else {
        Response::new(axum::body::Body::from(bytes))
    };
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache_control));
    if let Ok(len) = HeaderValue::from_str(&content_len.to_string()) {
        h.insert(header::CONTENT_LENGTH, len);
    }
    resp
}

fn html_response(body: Vec<u8>, cache: &'static str, head_only: bool) -> Response {
    let len = body.len();
    let mut resp =
        if head_only { Response::new(axum::body::Body::empty()) } else { Response::new(axum::body::Body::from(body)) };
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static("text/html; charset=utf-8"));
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    if let Ok(val) = HeaderValue::from_str(&len.to_string()) {
        h.insert(header::CONTENT_LENGTH, val);
    }
    resp
}

fn sanitize_rel_path(uri_path: &str) -> Option<PathBuf> {
    if uri_path.contains('\0') {
        return None;
    }
    let trimmed = uri_path.trim_start_matches('/');
    if trimmed.is_empty() {
        return Some(PathBuf::from("index.html"));
    }
    let mut out = PathBuf::new();
    for comp in Path::new(trimmed).components() {
        match comp {
            Component::Normal(part) => out.push(part),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => return None,
        }
    }
    if out.as_os_str().is_empty() {
        Some(PathBuf::from("index.html"))
    } else {
        Some(out)
    }
}

fn mime_for_path(path: &Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase().as_str() {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json; charset=utf-8",
        "webmanifest" => "application/manifest+json",
        "wasm" => "application/wasm",
        "txt" | "dck" => "text/plain; charset=utf-8",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "gif" => "image/gif",
        "ico" => "image/x-icon",
        "woff" => "font/woff",
        "woff2" => "font/woff2",
        "ttf" => "font/ttf",
        "mp3" => "audio/mpeg",
        "ogg" => "audio/ogg",
        "wav" => "audio/wav",
        _ => "application/octet-stream",
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            sig.recv().await;
        } else {
            std::future::pending::<()>().await;
        }
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {}
        _ = terminate => {}
    }
}

async fn stop_child(child: &mut Child, data_dir: &Path) {
    #[cfg(unix)]
    if let Some(pid) = child.id() {
        let _ = std::process::Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        if tokio::time::timeout(Duration::from_secs(5), child.wait()).await.is_ok() {
            let _ = fs::remove_file(data_dir.join("server.pid"));
            return;
        }
    }
    let _ = child.kill().await;
    let _ = child.wait().await;
    let _ = fs::remove_file(data_dir.join("server.pid"));
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_env("PLAYMAT_DESKTOP_LOG").unwrap_or_else(|_| "info".into()),
        )
        .init();

    let cli = parse_cli(env::args().skip(1))?;
    let data_dir = cli.data_dir.clone().unwrap_or_else(default_data_dir);
    let url = format!("http://localhost:{}", cli.web_port);

    let _lock = match acquire_instance_lock(&data_dir)? {
        LockOutcome::Acquired(lock) => lock,
        LockOutcome::AlreadyRunning(pid) => {
            info!("Playmat is already running (pid {pid}); opening {url}");
            if !cli.no_browser {
                open_browser(&url);
            }
            return Ok(());
        }
    };

    let paths = resolve_bundle_paths(&cli)?;
    let catalog_path = install_catalog_if_needed(&paths, &data_dir.join("cards-db"))?;

    let ready = Arc::new(AtomicBool::new(false));
    let app_state = Arc::new(AppState { web_dir: paths.web_dir.clone(), ready: ready.clone() });
    let router =
        Router::new().route("/__desktop/healthz", get(desktop_healthz)).fallback(serve_static).with_state(app_state);

    let web_addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::UNSPECIFIED), cli.web_port);
    let listener =
        TcpListener::bind(web_addr).await.with_context(|| format!("could not bind web server on {web_addr}"))?;
    info!("Serving web client from {} on {url}", paths.web_dir.display());

    let (shutdown_tx, shutdown_rx) = tokio::sync::oneshot::channel::<()>();
    let web_task = tokio::spawn(async move {
        let server = axum::serve(listener, router).with_graceful_shutdown(async {
            let _ = shutdown_rx.await;
        });
        if let Err(e) = server.await {
            error!("Web server error: {e}");
        }
    });

    let mut child = spawn_gateway(&paths, &data_dir, &catalog_path, cli.ws_port, cli.headless)?;
    info!("Spawned standalone playmat-gateway on ws://localhost:{}", cli.ws_port);

    let deadline = Instant::now() + Duration::from_secs(HEALTH_WAIT_SECS);
    loop {
        if let Some(status) = child.try_wait()? {
            let _ = shutdown_tx.send(());
            let _ = web_task.await;
            anyhow::bail!("playmat-gateway exited before becoming ready ({status})");
        }
        if probe_healthz(cli.ws_port).await {
            ready.store(true, Ordering::Release);
            info!("Playmat is ready at {url}");
            if !cli.no_browser {
                open_browser(&url);
            }
            break;
        }
        if Instant::now() >= deadline {
            stop_child(&mut child, &data_dir).await;
            let _ = shutdown_tx.send(());
            let _ = web_task.await;
            anyhow::bail!("timed out waiting for playmat-gateway /healthz on port {}", cli.ws_port);
        }
        tokio::time::sleep(Duration::from_millis(250)).await;
    }

    tokio::select! {
        _ = shutdown_signal() => {
            info!("Shutting down Playmat...");
        }
        status = child.wait() => {
            match status {
                Ok(s) => warn!("playmat-gateway exited ({s})"),
                Err(e) => error!("error waiting on playmat-gateway: {e}"),
            }
        }
    }

    stop_child(&mut child, &data_dir).await;
    let _ = shutdown_tx.send(());
    let _ = web_task.await;
    info!("Playmat stopped cleanly");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal() {
        assert_eq!(sanitize_rel_path("/"), Some(PathBuf::from("index.html")));
        assert_eq!(sanitize_rel_path("/assets/app.js"), Some(PathBuf::from("assets/app.js")));
        assert_eq!(sanitize_rel_path("/../etc/passwd"), None);
        assert_eq!(sanitize_rel_path("/a/../../b"), None);
        assert_eq!(sanitize_rel_path("/foo\0bar"), None);
    }

    #[test]
    fn recognizes_mime_types() {
        assert_eq!(mime_for_path(Path::new("app.wasm")), "application/wasm");
        assert_eq!(mime_for_path(Path::new("index.html")), "text/html; charset=utf-8");
        assert_eq!(mime_for_path(Path::new("bundle.mjs")), "text/javascript; charset=utf-8");
    }

    #[test]
    fn parses_healthz_status_line() {
        assert!(is_http_200(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok"));
        assert!(!is_http_200(b"HTTP/1.1 503 Service Unavailable\r\n"));
        assert!(!is_http_200(b""));
    }

    #[test]
    fn single_instance_lock_round_trip() {
        let dir = env::temp_dir().join(format!("playmat-desktop-lock-{}", process::id()));
        let _ = fs::remove_dir_all(&dir);
        let lock = acquire_instance_lock(&dir).unwrap();
        assert!(matches!(lock, LockOutcome::Acquired(_)));
        drop(lock);
        assert!(!dir.join("playmat-desktop.lock").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_cli_flags() {
        let cli =
            parse_cli(["--port", "18080", "--ws-port", "18082", "--headless"].into_iter().map(str::to_string)).unwrap();
        assert_eq!(cli.web_port, 18080);
        assert_eq!(cli.ws_port, 18082);
        assert!(cli.headless);
        assert!(cli.no_browser);
    }
}
