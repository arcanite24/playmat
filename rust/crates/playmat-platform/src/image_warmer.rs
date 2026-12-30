//! Server-side background image cache warmer (#660).
//!
//! Talks exclusively to the configured `imgcache` reverse proxy (`PLAYMAT_IMGCACHE_URL`, e.g. `http://imgcache:8080`)
//! over the internal Docker network, never to user-supplied URLs. Warms playable deck cards first, then optionally the
//! full card catalog, respecting Scryfall's rate-limit etiquette and backing off on 429/5xx responses. Cache hits
//! (`X-Cache-Status: HIT`) skip the upstream delay so re-runs and nightly refreshes stay fast.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use tracing::{info, warn};

const ALLOWED_SIZES: &[&str] = &["small", "normal", "large", "art_crop"];
const DEFAULT_SIZES: &[&str] = &["normal", "large"];
const DEFAULT_RATE: f64 = 4.5;
const MIN_RATE: f64 = 0.5;
const MAX_RATE: f64 = 8.0;
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const USER_AGENT: &str = "PlaymatServerImageWarmer/1.0 (+https://github.com/arcanite24/playmat)";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct PersistedConfig {
    #[serde(default)]
    nightly: bool,
    #[serde(default = "default_scope")]
    scope: String,
    #[serde(default = "default_sizes")]
    sizes: Vec<String>,
    #[serde(default = "default_rate")]
    rate: f64,
    #[serde(default)]
    last_run_at: Option<i64>,
    #[serde(default)]
    last_finished_at: Option<i64>,
    #[serde(default)]
    last_error: Option<String>,
}

impl Default for PersistedConfig {
    fn default() -> Self {
        Self {
            nightly: false,
            scope: default_scope(),
            sizes: default_sizes(),
            rate: default_rate(),
            last_run_at: None,
            last_finished_at: None,
            last_error: None,
        }
    }
}

fn default_scope() -> String {
    "decks".to_string()
}

fn default_sizes() -> Vec<String> {
    DEFAULT_SIZES.iter().map(|s| s.to_string()).collect()
}

fn default_rate() -> f64 {
    DEFAULT_RATE
}

#[derive(Clone, Debug, Default)]
struct WarmProgress {
    running: bool,
    phase: String,
    total: u64,
    done: u64,
    cached: u64,
    fetched: u64,
    missing: u64,
    failed: u64,
    bytes: u64,
    started_at: Option<i64>,
    finished_at: Option<i64>,
    last_error: Option<String>,
    active_scope: String,
    active_sizes: Vec<String>,
    active_rate: f64,
}

#[derive(Clone)]
struct Sources {
    deck_names: Vec<String>,
    all_names: Vec<String>,
}

pub struct ImageWarmer {
    base_url: Option<String>,
    state_path: Option<PathBuf>,
    config: Mutex<PersistedConfig>,
    progress: Mutex<WarmProgress>,
    sources: Mutex<Sources>,
    cancel: Arc<AtomicBool>,
    scheduler_started: AtomicBool,
}

fn now_ms() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as i64).unwrap_or(0)
}

pub fn normalize_scope(scope: Option<&str>) -> Result<String, String> {
    match scope.unwrap_or("decks").trim().to_ascii_lowercase().as_str() {
        "" | "decks" => Ok("decks".to_string()),
        "all" => Ok("all".to_string()),
        other => Err(format!("Unknown warm scope '{other}' (expected 'decks' or 'all')")),
    }
}

pub fn normalize_sizes(sizes: Option<&[String]>) -> Result<Vec<String>, String> {
    let Some(list) = sizes else {
        return Ok(default_sizes());
    };
    if list.is_empty() {
        return Ok(default_sizes());
    }
    let mut out = Vec::new();
    for raw in list {
        let s = raw.trim().to_ascii_lowercase();
        if !ALLOWED_SIZES.contains(&s.as_str()) {
            return Err(format!("Unsupported image size '{s}' (allowed: small, normal, large, art_crop)"));
        }
        if !out.contains(&s) {
            out.push(s);
        }
    }
    Ok(out)
}

pub fn clamp_rate(rate: Option<f64>) -> f64 {
    rate.unwrap_or(DEFAULT_RATE).clamp(MIN_RATE, MAX_RATE)
}

/// Expands card names (including split/DFC names with `" // "`) into `/img/api/cards/named` lookup entries.
pub fn lookups_for(name: &str) -> Vec<(String, bool)> {
    let faces: Vec<&str> = name.split(" // ").map(str::trim).filter(|s| !s.is_empty()).collect();
    let mut out = vec![(name.trim().to_string(), false)];
    if faces.len() > 1 {
        out.push((faces[0].to_string(), false));
        out.push((faces[0].to_string(), true));
        for face in &faces[1..] {
            out.push(((*face).to_string(), false));
        }
    }
    out
}

pub fn named_link(base_url: &str, exact: &str, size: &str, back: bool) -> String {
    let base = base_url.trim_end_matches('/');
    let mut url = url::Url::parse("https://api.scryfall.com/cards/named").expect("static url");
    {
        let mut q = url.query_pairs_mut();
        q.append_pair("exact", exact);
        q.append_pair("format", "image");
        q.append_pair("version", size);
        if back {
            q.append_pair("face", "back");
        }
    }
    format!("{base}/img/api/cards/named?{}", url.query().unwrap_or(""))
}

fn load_config(path: Option<&PathBuf>) -> PersistedConfig {
    let Some(p) = path else { return PersistedConfig::default() };
    fs::read_to_string(p).ok().and_then(|raw| serde_json::from_str(&raw).ok()).unwrap_or_default()
}

fn save_config(path: Option<&PathBuf>, cfg: &PersistedConfig) {
    let Some(p) = path else { return };
    if let Some(parent) = p.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let tmp = p.with_extension("json.tmp");
        if fs::write(&tmp, text).is_ok() {
            let _ = fs::rename(&tmp, p);
        }
    }
}

impl ImageWarmer {
    pub fn from_env(state_dir: Option<PathBuf>) -> Arc<Self> {
        let base_url = std::env::var("PLAYMAT_IMGCACHE_URL")
            .ok()
            .map(|s| s.trim().trim_end_matches('/').to_string())
            .filter(|s| !s.is_empty());
        let state_path = state_dir.map(|d| d.join("image-warmer.json"));
        Self::new(base_url, state_path)
    }

    pub fn new(base_url: Option<String>, state_path: Option<PathBuf>) -> Arc<Self> {
        let cfg = load_config(state_path.as_ref());
        let progress = WarmProgress {
            phase: "idle".to_string(),
            last_error: cfg.last_error.clone(),
            finished_at: cfg.last_finished_at,
            active_scope: cfg.scope.clone(),
            active_sizes: cfg.sizes.clone(),
            active_rate: cfg.rate,
            ..WarmProgress::default()
        };
        Arc::new(Self {
            base_url: base_url.map(|s| s.trim_end_matches('/').to_string()).filter(|s| !s.is_empty()),
            state_path,
            config: Mutex::new(cfg),
            progress: Mutex::new(progress),
            sources: Mutex::new(Sources { deck_names: Vec::new(), all_names: Vec::new() }),
            cancel: Arc::new(AtomicBool::new(false)),
            scheduler_started: AtomicBool::new(false),
        })
    }

    /// Populates the card name lists used by `"decks"` and `"all"` warming scopes.
    pub fn set_sources(&self, deck_names: Vec<String>, all_names: Vec<String>) {
        let mut s = self.sources.lock().unwrap();
        s.deck_names = dedupe_names(deck_names);
        s.all_names = dedupe_names(all_names);
    }

    /// Starts the lightweight background nightly scheduler once (no-op if `PLAYMAT_IMGCACHE_URL` is unset).
    pub fn start_scheduler(self: &Arc<Self>) {
        if self.base_url.is_none() || self.scheduler_started.swap(true, Ordering::SeqCst) {
            return;
        }
        let me = self.clone();
        tokio::spawn(async move {
            let mut ticker = tokio::time::interval(Duration::from_secs(15 * 60));
            loop {
                ticker.tick().await;
                let should_run = {
                    let cfg = me.config.lock().unwrap();
                    let prog = me.progress.lock().unwrap();
                    cfg.nightly && !prog.running && now_ms() - cfg.last_run_at.unwrap_or(0) >= DAY_MS
                };
                if should_run {
                    let (scope, sizes, rate) = {
                        let cfg = me.config.lock().unwrap();
                        (cfg.scope.clone(), cfg.sizes.clone(), cfg.rate)
                    };
                    let _ = me.start(Some(&scope), Some(&sizes), Some(rate));
                }
            }
        });
    }

    pub fn status(&self) -> Value {
        let cfg = self.config.lock().unwrap().clone();
        let prog = self.progress.lock().unwrap().clone();
        let (deck_count, all_count) = {
            let s = self.sources.lock().unwrap();
            (s.deck_names.len(), s.all_names.len())
        };
        json!({
            "available": self.base_url.is_some(),
            "running": prog.running,
            "scope": if prog.running { prog.active_scope } else { cfg.scope },
            "sizes": if prog.running { prog.active_sizes } else { cfg.sizes },
            "rate": if prog.running { prog.active_rate } else { cfg.rate },
            "nightly": cfg.nightly,
            "phase": prog.phase,
            "total": prog.total,
            "done": prog.done,
            "cached": prog.cached,
            "fetched": prog.fetched,
            "missing": prog.missing,
            "failed": prog.failed,
            "bytes": prog.bytes,
            "deckCards": deck_count,
            "catalogCards": all_count,
            "startedAt": prog.started_at,
            "finishedAt": prog.finished_at.or(cfg.last_finished_at),
            "lastRunAt": cfg.last_run_at,
            "lastError": prog.last_error.or(cfg.last_error),
        })
    }

    pub fn schedule(
        &self,
        nightly: bool,
        scope: Option<&str>,
        sizes: Option<&[String]>,
        rate: Option<f64>,
    ) -> Result<Value, String> {
        let scope = normalize_scope(scope)?;
        let sizes = normalize_sizes(sizes)?;
        let rate = clamp_rate(rate);
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.nightly = nightly;
            cfg.scope = scope;
            cfg.sizes = sizes;
            cfg.rate = rate;
            save_config(self.state_path.as_ref(), &cfg);
        }
        Ok(self.status())
    }

    pub fn stop(&self) -> Value {
        self.cancel.store(true, Ordering::SeqCst);
        let mut prog = self.progress.lock().unwrap();
        if prog.running {
            prog.phase = "stopping".to_string();
        }
        drop(prog);
        self.status()
    }

    pub fn start(
        self: &Arc<Self>,
        scope: Option<&str>,
        sizes: Option<&[String]>,
        rate: Option<f64>,
    ) -> Result<Value, String> {
        let Some(base_url) = self.base_url.clone() else {
            return Err("Image cache proxy URL is not configured (set PLAYMAT_IMGCACHE_URL)".to_string());
        };
        let scope = normalize_scope(scope)?;
        let sizes = normalize_sizes(sizes)?;
        let rate = clamp_rate(rate);
        {
            let mut prog = self.progress.lock().unwrap();
            if prog.running {
                return Ok(self.status());
            }
            prog.running = true;
            prog.phase = "preparing".to_string();
            prog.total = 0;
            prog.done = 0;
            prog.cached = 0;
            prog.fetched = 0;
            prog.missing = 0;
            prog.failed = 0;
            prog.bytes = 0;
            prog.started_at = Some(now_ms());
            prog.finished_at = None;
            prog.last_error = None;
            prog.active_scope = scope.clone();
            prog.active_sizes = sizes.clone();
            prog.active_rate = rate;
        }
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.scope = scope.clone();
            cfg.sizes = sizes.clone();
            cfg.rate = rate;
            cfg.last_run_at = Some(now_ms());
            cfg.last_error = None;
            save_config(self.state_path.as_ref(), &cfg);
        }
        self.cancel.store(false, Ordering::SeqCst);
        let me = self.clone();
        tokio::spawn(async move {
            me.run_job(base_url, scope, sizes, rate).await;
        });
        Ok(self.status())
    }

    async fn run_job(self: Arc<Self>, base_url: String, scope: String, sizes: Vec<String>, rate: f64) {
        let client = match reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .user_agent(USER_AGENT)
            .timeout(Duration::from_secs(20))
            .build()
        {
            Ok(c) => c,
            Err(e) => {
                self.finish(Some(format!("HTTP client error: {e}")), "error");
                return;
            }
        };

        let (mut names, all_names) = {
            let s = self.sources.lock().unwrap();
            (s.deck_names.clone(), s.all_names.clone())
        };

        if scope == "all" {
            let mut seen: HashSet<String> = names.iter().cloned().collect();
            if !all_names.is_empty() {
                for n in all_names {
                    if seen.insert(n.clone()) {
                        names.push(n);
                    }
                }
            } else {
                // Fallback to Scryfall's catalog via imgcache if engine card names weren't supplied.
                let cat_url = format!("{}/img/api/catalog/card-names", base_url.trim_end_matches('/'));
                match client.get(&cat_url).header("Accept", "application/json").send().await {
                    Ok(resp) if resp.status().is_success() => {
                        if let Ok(raw) = resp.bytes().await {
                            if let Ok(body) = serde_json::from_slice::<Value>(&raw) {
                                if let Some(arr) = body.get("data").and_then(Value::as_array) {
                                    for n in arr.iter().filter_map(Value::as_str) {
                                        let owned = n.to_string();
                                        if seen.insert(owned.clone()) {
                                            names.push(owned);
                                        }
                                    }
                                }
                            }
                        }
                    }
                    Ok(resp) => warn!("image warmer catalog fetch returned {}", resp.status()),
                    Err(e) => warn!("image warmer catalog fetch failed: {e}"),
                }
            }
        }

        if names.is_empty() {
            self.finish(Some("No card names available to warm".to_string()), "error");
            return;
        }

        let mut links: Vec<String> = Vec::with_capacity(names.len() * sizes.len());
        for name in &names {
            for (exact, back) in lookups_for(name) {
                for size in &sizes {
                    links.push(named_link(&base_url, &exact, size, back));
                }
            }
        }
        {
            let mut prog = self.progress.lock().unwrap();
            prog.phase = if scope == "all" { "catalog".to_string() } else { "decks".to_string() };
            prog.total = links.len() as u64;
        }

        info!("Image warmer started: scope={scope}, cards={}, lookups={}, rate={rate}/s", names.len(), links.len());
        let min_interval = Duration::from_secs_f64(1.0 / rate.max(MIN_RATE));
        let mut backoff_until = tokio::time::Instant::now();

        for link in links {
            if self.cancel.load(Ordering::SeqCst) {
                self.finish(None, "stopped");
                info!("Image warmer stopped by admin");
                return;
            }
            let now = tokio::time::Instant::now();
            if backoff_until > now {
                tokio::time::sleep(backoff_until - now).await;
            }
            let outcome = warm_one(&client, &base_url, &link).await;
            let waited_upstream = {
                let mut prog = self.progress.lock().unwrap();
                prog.done += 1;
                let mut waited = false;
                match outcome {
                    WarmOne::Hit(n) => {
                        prog.cached += 1;
                        prog.bytes += n;
                    }
                    WarmOne::Miss(n) => {
                        prog.fetched += 1;
                        prog.bytes += n;
                        waited = true;
                    }
                    WarmOne::Missing => {
                        prog.missing += 1;
                        waited = true;
                    }
                    WarmOne::RateLimited(retry_ms) => {
                        prog.failed += 1;
                        backoff_until = tokio::time::Instant::now() + Duration::from_millis(retry_ms);
                        waited = true;
                    }
                    WarmOne::Failed => {
                        prog.failed += 1;
                        waited = true;
                    }
                }
                waited
            };
            if waited_upstream {
                tokio::time::sleep(min_interval).await;
            }
        }

        self.finish(None, "done");
        info!("Image warmer finished: scope={scope}");
    }

    fn finish(&self, error: Option<String>, phase: &str) {
        let now = now_ms();
        {
            let mut prog = self.progress.lock().unwrap();
            prog.running = false;
            prog.phase = phase.to_string();
            prog.finished_at = Some(now);
            prog.last_error = error.clone();
        }
        {
            let mut cfg = self.config.lock().unwrap();
            cfg.last_finished_at = Some(now);
            cfg.last_error = error;
            save_config(self.state_path.as_ref(), &cfg);
        }
    }
}

enum WarmOne {
    Hit(u64),
    Miss(u64),
    Missing,
    RateLimited(u64),
    Failed,
}

async fn warm_one(client: &reqwest::Client, base_url: &str, link: &str) -> WarmOne {
    let resp = match client.get(link).header("Accept", "*/*").send().await {
        Ok(r) => r,
        Err(_) => return WarmOne::Failed,
    };
    let status = resp.status();
    let api_hit = resp
        .headers()
        .get("x-cache-status")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| s.eq_ignore_ascii_case("HIT"));
    if status == reqwest::StatusCode::NOT_FOUND {
        return WarmOne::Missing;
    }
    if status == reqwest::StatusCode::TOO_MANY_REQUESTS {
        let retry_ms = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
            .map(|s| s.saturating_mul(1000).min(60_000))
            .unwrap_or(4_000);
        return WarmOne::RateLimited(retry_ms);
    }
    if status.is_redirection() {
        let Some(loc) = resp.headers().get("location").and_then(|v| v.to_str().ok()) else {
            return WarmOne::Failed;
        };
        let img_url = if loc.starts_with('/') {
            if !loc.starts_with("/img/") {
                return WarmOne::Failed;
            }
            format!("{}{loc}", base_url.trim_end_matches('/'))
        } else {
            // Only follow redirects pointing back at our own imgcache proxy (never arbitrary origins).
            let parsed = match url::Url::parse(loc) {
                Ok(u) => u,
                Err(_) => return WarmOne::Failed,
            };
            if !parsed.path().starts_with("/img/") {
                return WarmOne::Failed;
            }
            match parsed.query() {
                Some(q) => format!("{}{}?{q}", base_url.trim_end_matches('/'), parsed.path()),
                None => format!("{}{}", base_url.trim_end_matches('/'), parsed.path()),
            }
        };
        let pic = match client.get(&img_url).header("Accept", "*/*").send().await {
            Ok(p) => p,
            Err(_) => return WarmOne::Failed,
        };
        if !pic.status().is_success() {
            return if pic.status() == reqwest::StatusCode::NOT_FOUND { WarmOne::Missing } else { WarmOne::Failed };
        }
        let img_hit = pic
            .headers()
            .get("x-cache-status")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|s| s.eq_ignore_ascii_case("HIT"));
        let len = pic.bytes().await.map(|b| b.len() as u64).unwrap_or(0);
        return if api_hit && img_hit { WarmOne::Hit(len) } else { WarmOne::Miss(len) };
    }
    if status.is_success() {
        let len = resp.bytes().await.map(|b| b.len() as u64).unwrap_or(0);
        return if api_hit { WarmOne::Hit(len) } else { WarmOne::Miss(len) };
    }
    WarmOne::Failed
}

fn dedupe_names(names: Vec<String>) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for raw in names {
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        let owned = trimmed.to_string();
        if seen.insert(owned.clone()) {
            out.push(owned);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_named_links_and_dfc_lookups() {
        let single = lookups_for("Lightning Bolt");
        assert_eq!(single, vec![("Lightning Bolt".to_string(), false)]);
        let dfc = lookups_for("Delver of Secrets // Insectile Aberration");
        assert_eq!(dfc.len(), 4);
        assert_eq!(dfc[2], ("Delver of Secrets".to_string(), true));
        let url = named_link("http://imgcache:8080/", "Delver of Secrets", "normal", true);
        assert_eq!(
            url,
            "http://imgcache:8080/img/api/cards/named?exact=Delver+of+Secrets&format=image&version=normal&face=back"
        );
    }

    #[test]
    fn validates_scope_sizes_rate_and_persists_schedule() {
        assert_eq!(normalize_scope(Some("all")).unwrap(), "all");
        assert!(normalize_scope(Some("bogus")).is_err());
        assert_eq!(
            normalize_sizes(Some(&["normal".into(), "normal".into(), "large".into()])).unwrap(),
            vec!["normal", "large"]
        );
        assert!(normalize_sizes(Some(&["png".into()])).is_err());
        assert_eq!(clamp_rate(Some(50.0)), MAX_RATE);
        assert_eq!(clamp_rate(Some(0.0)), MIN_RATE);

        let dir = std::env::temp_dir().join(format!("playmat-warmer-test-{}", uuid::Uuid::new_v4()));
        let state_path = dir.join("image-warmer.json");
        let warmer = ImageWarmer::new(None, Some(state_path.clone()));
        assert_eq!(warmer.status()["available"], false);
        assert!(warmer.start(Some("decks"), None, None).is_err());
        let scheduled = warmer.schedule(true, Some("all"), Some(&["normal".into()]), Some(3.0)).unwrap();
        assert_eq!(scheduled["nightly"], true);
        assert_eq!(scheduled["scope"], "all");
        assert_eq!(scheduled["rate"], 3.0);
        let reloaded = ImageWarmer::new(None, Some(state_path));
        assert_eq!(reloaded.status()["nightly"], true);
        assert_eq!(reloaded.status()["scope"], "all");
        let _ = fs::remove_dir_all(&dir);
    }
}
