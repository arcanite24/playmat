//! `playmat-worker run`: the worker's side of the coordinator's API (`playmat_swarm_proto::api`). It leases a unit,
//! fetches and checks its networks, plays it (heartbeating while it does), uploads every file to its presigned URL,
//! and completes the unit with the manifest. With `--when idle` it plays only while the machine is idle, and drops a
//! unit (`/fail`, so it goes to another worker) when the machine stops being idle.

use crate::{gpu, idle, read_json, run_unit, run_unit_with_infer, sha_file, verify_detailed, STRICT};
use playmat_swarm_proto::api::*;
use playmat_swarm_proto::{self as proto, GameSummary, ResultManifest, UnitKind, VerifyMode};
use reqwest::blocking::Client;
use reqwest::StatusCode;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub struct Opts {
    pub coordinator: String,
    pub token: String,
    pub name: String,
    pub jobs: usize,
    pub work: String,
    pub repo: String,
    /// play only while the machine is idle
    pub idle: bool,
    /// stop after this many units (0 = never)
    pub units: usize,
}

struct Api {
    http: Client,
    base: String,
    token: String,
}

impl Api {
    fn post<B: serde::Serialize>(&self, path: &str, body: &B) -> Result<reqwest::blocking::Response, String> {
        let res = self
            .http
            .post(format!("{}/api/v1{path}", self.base))
            .bearer_auth(&self.token)
            .json(body)
            .send()
            .map_err(|e| format!("{path}: {e}"))?;
        check(path, res)
    }

    fn post_retry<B: serde::Serialize>(&self, path: &str, body: &B) -> Result<(), String> {
        retry_http(path, || {
            self.post(path, body)?;
            Ok(())
        })
    }

    fn post_json_retry<B: serde::Serialize, T: serde::de::DeserializeOwned>(
        &self,
        path: &str,
        body: &B,
    ) -> Result<T, String> {
        retry_http(path, || self.post(path, body)?.json().map_err(|e| format!("{path}: {e}")))
    }
}

/// Returns true for client 4xx HTTP errors that should not be retried (excluding 408 Timeout and 429 Too Many Requests).
fn is_permanent_http_err(err: &str) -> bool {
    let Some((_, rest)) = err.split_once(": ") else {
        return false;
    };
    let code = rest.split_whitespace().next().unwrap_or("");
    code.len() == 3 && code.starts_with('4') && code != "408" && code != "429"
}

fn retry_http<T>(what: &str, mut f: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    let waits = [2u64, 5, 10];
    let mut attempt = 0usize;
    loop {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) if attempt < waits.len() && !is_permanent_http_err(&e) => {
                let wait = waits[attempt];
                attempt += 1;
                eprintln!("RETRY {what} ({attempt}/{}): {e} (waiting {wait}s)", waits.len());
                std::thread::sleep(Duration::from_secs(wait));
            }
            Err(e) => return Err(e),
        }
    }
}

fn check(what: &str, res: reqwest::blocking::Response) -> Result<reqwest::blocking::Response, String> {
    if res.status().is_success() {
        return Ok(res);
    }
    let status = res.status();
    Err(format!("{what}: {status} {}", res.text().unwrap_or_default().chars().take(300).collect::<String>()))
}

#[allow(dead_code)]
pub fn run(o: Opts) -> Result<(), String> {
    run_with_options(o, None, None, "python3".into())
}

pub fn run_with_options(
    o: Opts,
    control: Option<Arc<crate::ui::Control>>,
    gpu_label: Option<String>,
    infer_py: String,
) -> Result<(), String> {
    run_with_all_options(o, control, gpu_label, infer_py, false, crate::update::DEFAULT_UPDATE_REPO.into())
}

pub fn run_with_all_options(
    o: Opts,
    control: Option<Arc<crate::ui::Control>>,
    gpu_label: Option<String>,
    infer_py: String,
    auto_update: bool,
    update_repo: String,
) -> Result<(), String> {
    idle::lower_priority();
    let log = |msg: String| {
        println!("{msg}");
        if let Some(c) = &control {
            c.log(msg);
        }
    };
    let api = Api {
        http: Client::builder()
            .timeout(Duration::from_secs(300))
            .user_agent(concat!("playmat-worker/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| e.to_string())?,
        base: o.coordinator.trim_end_matches('/').to_string(),
        token: o.token.clone(),
    };
    let hello = Hello {
        name: o.name.clone(),
        build: option_env!("PLAYMAT_BUILD").unwrap_or("dev").into(),
        class: proto::determinism_class(STRICT),
        strict: STRICT,
        threads: o.jobs as u32,
        os: format!("{}-{}", std::env::consts::OS, std::env::consts::ARCH),
        gpu: gpu_label.clone(),
        max_obs: proto::MAX_OBS,
    };
    // the coordinator may be down or restarting: keep asking, up to every five minutes (a refused token still stops)
    let mut wait = 5;
    let reply: HelloReply = loop {
        match api.post("/hello", &hello) {
            Ok(r) => break r.json().map_err(|e| e.to_string())?,
            // "/hello: 401 Unauthorized ..." (from `check`): the coordinator answered and said no
            Err(e) if e.split_once(": ").is_some_and(|(_, r)| r.starts_with('4')) => return Err(e),
            Err(e) => {
                eprintln!("HELLO {e}, again in {wait} s");
                if let Some(c) = &control {
                    c.set_status("reconnecting", None);
                    c.log(format!("HELLO {e}, retry in {wait}s"));
                }
                std::thread::sleep(Duration::from_secs(wait));
                wait = (wait * 2).min(300);
            }
        }
    };
    log(format!("WORKER {} (host {}) at {}, class {}, {} jobs", o.name, reply.host, api.base, hello.class, o.jobs));
    let nets_dir = format!("{}/nets", o.work);
    std::fs::create_dir_all(&nets_dir).map_err(|e| format!("{nets_dir}: {e}"))?;
    let mut done = 0;
    let mut waiting = false;
    let mut empty_since: Option<std::time::Instant> = None;
    let run_started = std::time::Instant::now();
    let max_empty_secs: u64 =
        std::env::var("MANA_MAX_EMPTY_SECS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    let max_runtime_secs: u64 =
        std::env::var("MANA_MAX_RUNTIME_SECS").ok().and_then(|v| v.trim().parse().ok()).unwrap_or(0);
    let mut gpu_pool: Option<(Vec<String>, bool, gpu::InferSidecarPool)> = None;
    let mut prev_mode = None;
    let mut day_target = 4;
    let mut cpu_retry_at = run_started;
    let mut gpu_drop_retry: Option<(String, u32)> = None;
    let mut last_update_check =
        std::time::Instant::now().checked_sub(Duration::from_secs(2 * 3600)).unwrap_or_else(std::time::Instant::now);
    let update_pubkey =
        std::env::var("MANA_UPDATE_PUBKEY").unwrap_or_else(|_| crate::update::DEFAULT_RELEASE_PUBKEY_HEX.into());
    if auto_update {
        match crate::update::sync_suites(&update_repo, &update_pubkey, std::path::Path::new(&o.repo), None) {
            Ok(Some((tag, n))) => log(format!("SUITES synced {n} files ({tag}) into {}", o.repo)),
            Ok(None) => {}
            Err(e) => log(format!("SUITES startup sync skipped: {e}")),
        }
    }
    loop {
        if max_runtime_secs > 0 && run_started.elapsed() >= Duration::from_secs(max_runtime_secs) {
            drop(gpu_pool.take());
            log(format!(
                "EXIT reached max runtime ({} s >= {} s); recycling worker cleanly",
                run_started.elapsed().as_secs(),
                max_runtime_secs
            ));
            return Ok(());
        }
        if auto_update && last_update_check.elapsed() >= Duration::from_secs(2 * 3600) {
            last_update_check = std::time::Instant::now();
            match crate::update::check_or_apply_with_repo(
                &update_repo,
                &update_pubkey,
                true,
                false,
                Some(std::path::Path::new(&o.repo)),
            ) {
                Ok(crate::update::UpdateOutcome::Updated { tag, path }) => {
                    drop(gpu_pool.take());
                    log(format!("UPDATE installed signed release {tag}; restarting worker"));
                    #[cfg(unix)]
                    {
                        use std::os::unix::process::CommandExt;
                        let err = std::process::Command::new(&path).args(std::env::args_os().skip(1)).exec();
                        log(format!("UPDATE in-place exec failed ({err}); exiting for supervisor restart"));
                    }
                    #[cfg(not(unix))]
                    let _ = &path;
                    return Ok(());
                }
                Ok(crate::update::UpdateOutcome::UpToDate { .. }) => {}
                Ok(crate::update::UpdateOutcome::Available { .. }) => {}
                Err(e) => log(format!("UPDATE check skipped: {e}")),
            }
        }
        if let Some(c) = &control {
            if c.paused.load(Ordering::Relaxed) {
                gpu_pool = None;
                c.set_status("paused", None);
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
        }
        let idle_only = control.as_ref().map_or(o.idle, |c| c.idle_only.load(Ordering::Relaxed));
        if idle_only {
            if std::time::Instant::now() < cpu_retry_at {
                std::thread::sleep(Duration::from_secs(1));
                continue;
            }
            if let Some(why) = idle::busy(false) {
                gpu_pool = None;
                if let Some(c) = &control {
                    c.set_status("waiting (machine busy)", None);
                }
                log(format!("WAIT {why}"));
                std::thread::sleep(Duration::from_secs(reply.poll_secs));
                continue;
            }
        }
        let res = match api.post("/lease", &LeaseRequest { host: reply.host }) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("LEASE {e}");
                if let Some(c) = &control {
                    c.log(format!("LEASE {e}"));
                }
                std::thread::sleep(Duration::from_secs(reply.poll_secs));
                continue;
            }
        };
        if res.status() == StatusCode::NO_CONTENT {
            // Release VRAM whenever the queue empties (e.g. while local trainer runs train.py)
            gpu_pool = None;
            let since = *empty_since.get_or_insert_with(std::time::Instant::now);
            if max_empty_secs > 0 && since.elapsed() >= Duration::from_secs(max_empty_secs) {
                log(format!(
                    "EXIT queue empty for {} s (max_empty_secs={max_empty_secs}); shutting down cleanly",
                    since.elapsed().as_secs()
                ));
                return Ok(());
            }
            if let Some(c) = &control {
                c.set_status("waiting for work", None);
            }
            if !waiting {
                log(format!(
                    "WAIT no unit for this host ({}, build {}): asking every {} s",
                    hello.class, hello.build, reply.poll_secs
                ));
                waiting = true;
            }
            std::thread::sleep(Duration::from_secs(reply.poll_secs));
            continue;
        }
        waiting = false;
        empty_since = None;
        let lease: Lease = res.json().map_err(|e| e.to_string())?;
        let id = lease.unit.id.clone();
        if auto_update {
            let suite_file =
                std::path::Path::new(&o.repo).join("archbench").join(&lease.unit.pins.suite).join("suite.json");
            if !suite_file.is_file() {
                match crate::update::sync_suites(
                    &update_repo,
                    &update_pubkey,
                    std::path::Path::new(&o.repo),
                    Some(&lease.unit.pins.suite),
                ) {
                    Ok(Some((tag, n))) => {
                        log(format!("SUITES synced {n} files ({tag}) for missing suite {}", lease.unit.pins.suite))
                    }
                    Ok(None) => {}
                    Err(e) => log(format!("SUITES on-demand sync skipped: {e}")),
                }
            }
        }
        let day_low = idle::is_day_low_priority();
        idle::apply_schedule_priority(day_low);
        let base_jobs = control.as_ref().map_or(o.jobs, |c| c.jobs.load(Ordering::Relaxed));
        let limit = idle::scheduled_jobs(base_jobs);
        let adaptive = day_low && idle::adaptive_day() && proto::unit_uses_gpu(lease.unit.kind, &lease.unit.pins);
        let active_jobs = if adaptive { idle::adaptive_jobs(limit, day_target) } else { limit };
        if idle::has_power_schedule() && prev_mode != Some((day_low, active_jobs)) {
            prev_mode = Some((day_low, active_jobs));
            if day_low {
                log(format!("POWER MODE day low-priority ({active_jobs} jobs, IDLE priority, adaptive={adaptive})"));
            } else {
                log(format!("POWER MODE night full-power ({active_jobs} jobs, full GPU batching)"));
            }
        }
        if let Some(c) = &control {
            c.set_status("working", Some(id.clone()));
            c.log(format!("LEASE {id} ({} games, {active_jobs} jobs)", lease.unit.games));
        }
        let active_o = Opts {
            coordinator: o.coordinator.clone(),
            token: o.token.clone(),
            name: o.name.clone(),
            jobs: active_jobs,
            work: o.work.clone(),
            repo: o.repo.clone(),
            idle: idle_only,
            units: o.units,
        };
        match play(&api, &active_o, &nets_dir, lease, control.as_ref(), &infer_py, day_low, &mut gpu_pool) {
            Ok(games) => {
                day_target = if adaptive { (active_jobs + 1).min(limit) } else { 4 };
                gpu_drop_retry = None;
                log(format!("DONE {id}: {games} games"));
                if let Some(c) = &control {
                    c.record_done(games);
                }
            }
            // If a GPU sidecar dropped mid-unit >= 3 consecutive times on the same unit, report a hard failure
            Err(e) if e.starts_with("stopped: GPU inference") => {
                day_target = 2;
                gpu_pool = None;
                let count = match &gpu_drop_retry {
                    Some((prev_id, n)) if prev_id == &id => n + 1,
                    _ => 1,
                };
                if count >= 3 {
                    gpu_drop_retry = None;
                    eprintln!("FAIL {id}: {e} (after {count} retries)");
                    if let Some(c) = &control {
                        c.log(format!("FAIL {id}: {e} (after {count} retries)"));
                    }
                    let _ = api
                        .post(&format!("/units/{id}/fail"), &Fail { reason: format!("{e} (after {count} retries)") });
                } else {
                    gpu_drop_retry = Some((id.clone(), count));
                    log(format!("RELEASE {id}: {e} (retry {count}/3)"));
                    if let Some(c) = &control {
                        c.set_status("paused", None);
                    }
                    let _ = api.post(&format!("/units/{id}/release"), &serde_json::json!({}));
                }
            }
            // stopped for the host's sake (not idle, paused, or the lease moved on): hand it back without counting a failure
            Err(e) if e.starts_with("stopped:") => {
                day_target = 2;
                gpu_pool = None;
                log(format!("RELEASE {id}: {e}"));
                if e.starts_with("stopped: other processes use ") {
                    cpu_retry_at = std::time::Instant::now() + Duration::from_secs(90);
                }
                if let Some(c) = &control {
                    c.set_status("paused", None);
                }
                let _ = api.post(&format!("/units/{id}/release"), &serde_json::json!({}));
            }
            Err(e) => {
                day_target = 2;
                gpu_pool = None;
                eprintln!("FAIL {id}: {e}");
                if let Some(c) = &control {
                    c.log(format!("FAIL {id}: {e}"));
                }
                let _ = api.post(&format!("/units/{id}/fail"), &Fail { reason: e });
            }
        }
        let _ = std::fs::remove_dir_all(format!("{}/units/{id}", o.work));
        done += 1;
        if o.units > 0 && done >= o.units {
            return Ok(());
        }
    }
}

/// Fetches a network unless the cache has it, and checks its hash either way
fn fetch_net(api: &Api, nets_dir: &str, n: &proto::NetRef) -> Result<(), String> {
    let path = format!("{nets_dir}/{}.pmnet", n.sha256);
    if sha_file(&path).ok().as_deref() == Some(n.sha256.as_str()) {
        return Ok(());
    }
    // the coordinator redirects to the store; reqwest drops the bearer token on a redirect to another host
    let bytes = retry_http(&format!("network {}", &n.sha256[..12.min(n.sha256.len())]), || {
        let res = api.http.get(&n.url).bearer_auth(&api.token).send().map_err(|e| format!("{}: {e}", n.url))?;
        let bytes = check(&n.url, res)?.bytes().map_err(|e| format!("{}: {e}", n.url))?;
        let sha = proto::sha256_hex(&bytes);
        if sha != n.sha256 {
            return Err(format!("network {}: the download is {sha}", n.sha256));
        }
        Ok(bytes)
    })?;
    let tmp = format!("{path}.part");
    std::fs::write(&tmp, &bytes).map_err(|e| format!("{tmp}: {e}"))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("{path}: {e}"))
}

#[allow(clippy::too_many_arguments)]
fn play(
    api: &Api,
    o: &Opts,
    nets_dir: &str,
    lease: Lease,
    control: Option<&Arc<crate::ui::Control>>,
    infer_py: &str,
    day_low: bool,
    gpu_pool: &mut Option<(Vec<String>, bool, gpu::InferSidecarPool)>,
) -> Result<usize, String> {
    if lease.unit.kind == UnitKind::Verify {
        return play_verify(api, o, nets_dir, lease, day_low, control);
    }
    let id = lease.unit.id.clone();
    proto::check_unit(&lease.unit)?;
    for n in &lease.unit.nets {
        fetch_net(api, nets_dir, n)?;
    }
    let dir = format!("{}/units/{id}", o.work);
    let out = format!("{dir}/out");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{dir}: {e}"))?;
    let unit_path = format!("{dir}/unit.json");
    std::fs::write(&unit_path, serde_json::to_string_pretty(&lease.unit).unwrap()).map_err(|e| e.to_string())?;
    println!("PLAY {id}: {} games from deal {} ({} jobs)", lease.unit.games, lease.unit.seed, o.jobs);

    let mut infer_urls = BTreeMap::new();
    if proto::unit_uses_gpu(lease.unit.kind, &lease.unit.pins) {
        let mut entries = Vec::new();
        let mut seen = BTreeMap::new();
        for n in &lease.unit.nets {
            if seen.insert(n.sha256.clone(), ()).is_none() {
                entries.push((n.sha256.clone(), format!("{nets_dir}/{}.pmnet", n.sha256)));
            }
        }
        let want_key: Vec<String> = seen.into_keys().collect();
        let reuse = gpu_pool.as_mut().is_some_and(|(k, lp, pool)| *k == want_key && *lp == day_low && pool.is_alive());
        if reuse {
            let (_, _, pool) = gpu_pool.as_ref().unwrap();
            infer_urls = pool.urls.clone();
            println!("GPU SIDECAR POOL reused ({} models, low_prio={day_low})", infer_urls.len());
        } else {
            *gpu_pool = None;
            if !entries.is_empty() {
                let compile = std::env::var("MANA_INFER_COMPILE")
                    .map_or(cfg!(target_os = "linux"), |v| v == "1" || v.eq_ignore_ascii_case("true"));
                let pool =
                    gpu::InferSidecarPool::spawn_multi(infer_py, &o.repo, &entries, "auto", true, compile, day_low)?;
                for (sha, url) in &pool.urls {
                    println!("GPU SIDECAR {} -> {}", &sha[..12.min(sha.len())], url);
                }
                infer_urls = pool.urls.clone();
                *gpu_pool = Some((want_key, day_low, pool));
            }
        }
    } else {
        *gpu_pool = None;
    }

    let watcher = spawn_watcher(api, o.idle, &id, lease.lease_secs, day_low, control.cloned());
    let played = run_unit_with_infer(&unit_path, &out, nets_dir, &o.repo, o.jobs, &watcher.stop, &infer_urls);
    if let Some(w) = watcher.finish() {
        return Err(format!("stopped: {w}"));
    }
    played?;

    let manifest: ResultManifest = read_json(&format!("{out}/manifest.json"))?;
    let mut files = Vec::new();
    for (path, sha) in &manifest.files {
        let size = std::fs::metadata(format!("{out}/{path}")).map_err(|e| format!("{path}: {e}"))?.len();
        files.push(FileInfo { path: path.clone(), size, sha256: sha.clone() });
    }
    let urls: Urls = api.post_json_retry(&format!("/units/{id}/uploads"), &UploadRequest { files })?;
    for (path, url) in &urls.urls {
        let body = std::fs::read(format!("{out}/{path}")).map_err(|e| format!("{path}: {e}"))?;
        let mut tries = 0;
        loop {
            let res = api.http.put(url).header("content-length", body.len()).body(body.clone()).send();
            match res.map_err(|e| e.to_string()).and_then(|r| check(path, r)) {
                Ok(_) => break,
                Err(e) if tries < 3 => {
                    tries += 1;
                    eprintln!("UPLOAD {path}: {e}, again");
                    std::thread::sleep(Duration::from_secs(5 * tries));
                }
                Err(e) => return Err(format!("upload {path}: {e}")),
            }
        }
    }
    let games = manifest.games.len();
    api.post_retry(&format!("/units/{id}/complete"), &Complete { manifest })?;
    Ok(games)
}

struct Watcher {
    stop: Arc<AtomicBool>,
    finished: Arc<AtomicBool>,
    why: Arc<std::sync::Mutex<Option<String>>>,
    handle: std::thread::JoinHandle<()>,
}

impl Watcher {
    fn finish(self) -> Option<String> {
        self.finished.store(true, Ordering::Relaxed);
        let _ = self.handle.join();
        self.why.lock().unwrap().take()
    }
}

// Only CPU contention gets a grace period. User input, battery and pause still stop immediately.
fn sustained_busy(reason: Option<String>, consecutive: &mut u8) -> Option<String> {
    if reason.as_deref().is_some_and(|s| s.starts_with("other processes use ")) {
        *consecutive += 1;
        if *consecutive < 3 {
            return None;
        }
    } else {
        *consecutive = 0;
    }
    reason
}

#[test]
fn short_cpu_spikes_do_not_cancel_work() {
    let mut n = 0;
    let cpu = || Some("other processes use 29% CPU".to_string());
    assert_eq!(sustained_busy(cpu(), &mut n), None);
    assert_eq!(sustained_busy(None, &mut n), None);
    assert_eq!(sustained_busy(cpu(), &mut n), None);
    assert!(sustained_busy(Some("in use".into()), &mut n).is_some());
    assert_eq!(sustained_busy(cpu(), &mut n), None);
    assert_eq!(sustained_busy(cpu(), &mut n), None);
    assert_eq!(sustained_busy(cpu(), &mut n), cpu());
}

fn spawn_watcher(
    api: &Api,
    idle_rules: bool,
    id: &str,
    lease_secs: u64,
    started_day_low: bool,
    control: Option<Arc<crate::ui::Control>>,
) -> Watcher {
    let stop = Arc::new(AtomicBool::new(false));
    let finished = Arc::new(AtomicBool::new(false));
    let why: Arc<std::sync::Mutex<Option<String>>> = Arc::default();
    let handle = {
        let (stop, finished, why) = (stop.clone(), finished.clone(), why.clone());
        let (http, base, token, id) = (api.http.clone(), api.base.clone(), api.token.clone(), id.to_string());
        let beat = Duration::from_secs((lease_secs / 3).clamp(15, 300));
        let idle_poll = Duration::from_secs(if cfg!(windows) { 2 } else { 15 });
        std::thread::spawn(move || {
            let mut consecutive = 0;
            let (mut beat_at, mut check_at) = (std::time::Instant::now(), std::time::Instant::now());
            while !finished.load(Ordering::Relaxed) {
                std::thread::sleep(Duration::from_secs(1));
                if let Some(c) = &control {
                    if c.paused.load(Ordering::Relaxed) {
                        *why.lock().unwrap() = Some("paused from local UI".into());
                        stop.store(true, Ordering::Relaxed);
                        return;
                    }
                }
                if !started_day_low && idle::is_day_low_priority() {
                    *why.lock().unwrap() = Some("entered daytime low-priority window".into());
                    stop.store(true, Ordering::Relaxed);
                    return;
                }
                if idle_rules && check_at.elapsed() >= idle_poll {
                    check_at = std::time::Instant::now();
                    if let Some(w) = sustained_busy(idle::busy(true), &mut consecutive) {
                        *why.lock().unwrap() = Some(w);
                        stop.store(true, Ordering::Relaxed);
                        return;
                    }
                }
                if beat_at.elapsed() >= beat {
                    beat_at = std::time::Instant::now();
                    let res = http.post(format!("{base}/api/v1/units/{id}/heartbeat")).bearer_auth(&token).send();
                    if res.is_ok_and(|r| r.status() == StatusCode::CONFLICT) {
                        *why.lock().unwrap() = Some("the lease went to another host".into());
                        stop.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            }
        })
    };
    Watcher { stop, finished, why, handle }
}

/// Executes a `UnitKind::Verify` unit (either `Replay` or `Rerun`) and posts its `VerifyReport`.
fn play_verify(
    api: &Api,
    o: &Opts,
    nets_dir: &str,
    lease: Lease,
    day_low: bool,
    control: Option<&Arc<crate::ui::Control>>,
) -> Result<usize, String> {
    let id = lease.unit.id.clone();
    proto::check_unit(&lease.unit)?;
    let spec = lease.unit.verify.clone().ok_or("verify unit missing spec")?;
    let dir = format!("{}/units/{id}", o.work);
    let orig_dir = format!("{dir}/orig");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&orig_dir).map_err(|e| format!("{orig_dir}: {e}"))?;

    println!("VERIFY {id}: {:?} of {} ({} games)", spec.mode, spec.target_unit, lease.unit.games);
    let started = std::time::Instant::now();

    // Download every uploaded file and verify its sha256 against the claimed manifest
    let mut file_mismatches: Vec<String> = Vec::new();
    for (path, expected_sha) in &spec.manifest.files {
        if path.contains('/') || path.contains('\\') || path.contains("..") {
            file_mismatches.push(path.clone());
            continue;
        }
        let Some(url) = spec.files.get(path) else {
            file_mismatches.push(path.clone());
            continue;
        };
        let bytes = retry_http(&format!("download {path}"), || {
            let res = api.http.get(url).send().map_err(|e| format!("download {path}: {e}"))?;
            check(path, res)?.bytes().map_err(|e| format!("download {path}: {e}"))
        })?;
        let got_sha = proto::sha256_hex(&bytes);
        if got_sha != *expected_sha {
            file_mismatches.push(path.clone());
        }
        std::fs::write(format!("{orig_dir}/{path}"), &bytes).map_err(|e| format!("{path}: {e}"))?;
    }

    let mut target_unit = lease.unit.clone();
    target_unit.id = spec.target_unit.clone();
    target_unit.kind = spec.target_kind;
    target_unit.verify = None;

    let report = match spec.mode {
        VerifyMode::Replay => {
            std::fs::write(format!("{orig_dir}/unit.json"), serde_json::to_string_pretty(&target_unit).unwrap())
                .map_err(|e| e.to_string())?;
            std::fs::write(format!("{orig_dir}/manifest.json"), serde_json::to_string_pretty(&spec.manifest).unwrap())
                .map_err(|e| e.to_string())?;
            let out = verify_detailed(&orig_dir, &o.repo)?;
            for f in out.file_mismatches {
                if !file_mismatches.contains(&f) {
                    file_mismatches.push(f);
                }
            }
            let passed = out.passed && file_mismatches.is_empty();
            let reason = if passed || !out.passed {
                out.reason
            } else {
                format!("uploaded file hash mismatch: {file_mismatches:?}")
            };
            VerifyReport {
                mode: spec.mode,
                target_unit: spec.target_unit.clone(),
                passed,
                reason,
                mismatches: out.mismatches,
                file_mismatches,
                elapsed_ms: started.elapsed().as_millis() as u64,
            }
        }
        VerifyMode::Rerun => {
            for n in &target_unit.nets {
                fetch_net(api, nets_dir, n)?;
            }
            let target_unit_path = format!("{dir}/target_unit.json");
            let rerun_dir = format!("{dir}/rerun");
            std::fs::write(&target_unit_path, serde_json::to_string_pretty(&target_unit).unwrap())
                .map_err(|e| e.to_string())?;

            let watcher = spawn_watcher(api, o.idle, &id, lease.lease_secs, day_low, control.cloned());
            let played = run_unit(&target_unit_path, &rerun_dir, nets_dir, &o.repo, o.jobs, &watcher.stop);
            if let Some(w) = watcher.finish() {
                return Err(format!("stopped: {w}"));
            }
            played?;

            let rerun: ResultManifest = read_json(&format!("{rerun_dir}/manifest.json"))?;
            compare_rerun(
                &spec.manifest,
                &rerun,
                file_mismatches,
                spec.target_unit.clone(),
                started.elapsed().as_millis() as u64,
                Some(&orig_dir),
                Some(&rerun_dir),
            )
        }
    };

    let games = lease.unit.games as usize;
    api.post_retry(&format!("/units/{id}/verify-complete"), &report)?;
    println!(
        "VERIFIED {id} ({:?} of {}): {} ({})",
        report.mode,
        report.target_unit,
        if report.passed { "PASS" } else { "MISMATCH" },
        report.reason
    );
    Ok(games)
}

/// Canonicalizes `net=<host-path>/<64-hex>.pmnet` and `rollout=<host-path>/<64-hex>.pmnet` tokens
/// back to `net=@<64-hex>` / `rollout=@<64-hex>` and strips the trailing `+threads=1+par=1` suffix
/// that pre-v0.1.4 workers appended to `Entrant.name` in `w.games.jsonl`.
fn canonicalize_net_paths(cfg: &str) -> String {
    let cfg = cfg.strip_suffix("+threads=1+par=1").unwrap_or(cfg);
    cfg.split('+')
        .map(|part| {
            for prefix in ["net=", "rollout="] {
                if let Some(val) = part.strip_prefix(prefix) {
                    if let Some(stem) = val.strip_suffix(".pmnet") {
                        let base = stem.rsplit(['/', '\\']).next().unwrap_or(stem);
                        if base.len() == 64 && base.bytes().all(|b| b.is_ascii_hexdigit()) {
                            return format!("{prefix}@{base}");
                        }
                    }
                }
            }
            part.to_string()
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Checks whether two `w.games.jsonl` files are identical once host-local `.pmnet` paths in
/// `"opponent"` are canonicalized to `@<sha256>`. Every other field (deal, decks, learner,
/// turns, first, unit, game, result, tag, and exact net sha256) must still match identically.
fn games_jsonl_equiv(orig_path: &str, rerun_path: &str) -> bool {
    let (Ok(a), Ok(b)) = (std::fs::read_to_string(orig_path), std::fs::read_to_string(rerun_path)) else {
        return false;
    };
    let la: Vec<&str> = a.lines().collect();
    let lb: Vec<&str> = b.lines().collect();
    if la.len() != lb.len() {
        return false;
    }
    for (sa, sb) in la.iter().zip(lb.iter()) {
        let (Ok(mut va), Ok(mut vb)) =
            (serde_json::from_str::<serde_json::Value>(sa), serde_json::from_str::<serde_json::Value>(sb))
        else {
            return false;
        };
        for v in [&mut va, &mut vb] {
            if let Some(opp) = v.get_mut("opponent").and_then(|x| x.as_str()).map(canonicalize_net_paths) {
                v["opponent"] = serde_json::Value::String(opp);
            }
        }
        if va != vb {
            return false;
        }
    }
    true
}

fn compare_rerun(
    claimed: &ResultManifest,
    rerun: &ResultManifest,
    mut file_mismatches: Vec<String>,
    target_unit: String,
    elapsed_ms: u64,
    orig_dir: Option<&str>,
    rerun_dir: Option<&str>,
) -> VerifyReport {
    let mut problems: Vec<String> = Vec::new();
    let mut mismatches: Vec<u64> = Vec::new();

    if claimed.failed != rerun.failed {
        problems.push(format!("failed deals differ: claimed {:?}, rerun {:?}", claimed.failed, rerun.failed));
        mismatches.extend(&claimed.failed);
        mismatches.extend(&rerun.failed);
    }

    let c_map: BTreeMap<u64, &GameSummary> = claimed.games.iter().map(|g| (g.deal, g)).collect();
    let r_map: BTreeMap<u64, &GameSummary> = rerun.games.iter().map(|g| (g.deal, g)).collect();
    for (&deal, rg) in &r_map {
        match c_map.get(&deal) {
            None => {
                problems.push(format!("deal {deal}: missing from claimed manifest"));
                mismatches.push(deal);
            }
            Some(cg) => {
                if cg.winner != rg.winner
                    || cg.learner != rg.learner
                    || cg.opponent != rg.opponent
                    || cg.turns != rg.turns
                    || cg.answers != rg.answers
                    || cg.recorded != rg.recorded
                    || cg.log_sha256 != rg.log_sha256
                    || cg.steps_sha256 != rg.steps_sha256
                {
                    problems.push(format!(
                        "deal {deal}: mismatch (log {}, steps {})",
                        if cg.log_sha256 == rg.log_sha256 { "same" } else { "DIFF" },
                        if cg.steps_sha256 == rg.steps_sha256 { "same" } else { "DIFF" }
                    ));
                    mismatches.push(deal);
                }
            }
        }
    }
    for &deal in c_map.keys() {
        if !r_map.contains_key(&deal) {
            problems.push(format!("deal {deal}: extra game in claimed manifest"));
            mismatches.push(deal);
        }
    }

    // Compare every uploaded file's sha256 against the bit-exact rerun shard files
    for (name, r_sha) in &rerun.files {
        match claimed.files.get(name) {
            Some(c_sha) if c_sha == r_sha => {}
            Some(_)
                if name == "w.games.jsonl"
                    && !file_mismatches.contains(name)
                    && orig_dir.zip(rerun_dir).is_some_and(|(od, rd)| {
                        games_jsonl_equiv(&format!("{od}/{name}"), &format!("{rd}/{name}"))
                    }) => {}
            _ => {
                problems.push(format!("file {name}: hash differs from rerun"));
                if !file_mismatches.contains(name) {
                    file_mismatches.push(name.clone());
                }
            }
        }
    }
    for name in claimed.files.keys() {
        if !rerun.files.contains_key(name) {
            problems.push(format!("file {name}: unexpected extra file"));
            if !file_mismatches.contains(name) {
                file_mismatches.push(name.clone());
            }
        }
    }
    if !file_mismatches.is_empty() && problems.is_empty() {
        problems.push(format!("uploaded file hash mismatch: {file_mismatches:?}"));
    }

    mismatches.sort();
    mismatches.dedup();
    file_mismatches.sort();
    file_mismatches.dedup();
    let passed = problems.is_empty() && mismatches.is_empty() && file_mismatches.is_empty();
    let reason = if passed {
        format!("rerun matched {} games and {} files bit-for-bit", rerun.games.len(), rerun.files.len())
    } else {
        problems.iter().take(5).cloned().collect::<Vec<_>>().join("; ")
    };
    VerifyReport { mode: VerifyMode::Rerun, target_unit, passed, reason, mismatches, file_mismatches, elapsed_ms }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "8994d563d3d71bf6f2583807129c8a612a22438e93e56af90d57e569bb600a8c";
    const OTHER_SHA: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

    #[test]
    fn canonicalizes_unix_and_windows_net_paths() {
        let canonical = format!("cfg:ismcts+iters=192+net=@{SHA}+leaf_blend=300");
        assert_eq!(
            canonicalize_net_paths(&format!(
                "cfg:ismcts+iters=192+net=/work/nets/{SHA}.pmnet+leaf_blend=300+threads=1+par=1"
            )),
            canonical
        );
        assert_eq!(
            canonicalize_net_paths(&format!(
                r"cfg:ismcts+iters=192+net=C:\Users\arcan\AppData\Local\ManaAtHome\work\nets\{SHA}.pmnet+leaf_blend=300+threads=1+par=1"
            )),
            canonical
        );
        assert_eq!(canonicalize_net_paths(&canonical), canonical);
        assert_eq!(canonicalize_net_paths("host@s4"), "host@s4");
    }

    #[test]
    fn games_jsonl_equiv_tolerates_host_net_paths_only() {
        let dir = std::env::temp_dir().join(format!("mana-jsonl-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let a = dir.join("orig.jsonl");
        let b = dir.join("rerun.jsonl");

        let line_unix = format!(
            r#"{{"deal":1,"decks":["a","b"],"first":0,"game":1,"learner":0,"opponent":"cfg:ismcts+net=/work/nets/{SHA}.pmnet+threads=1+par=1","result":1,"tag":1,"turns":12,"unit":"u1"}}"#
        );
        let line_canon = format!(
            r#"{{"deal":1,"decks":["a","b"],"first":0,"game":1,"learner":0,"opponent":"cfg:ismcts+net=@{SHA}","result":1,"tag":1,"turns":12,"unit":"u1"}}"#
        );
        std::fs::write(&a, format!("{line_unix}\n")).unwrap();
        std::fs::write(&b, format!("{line_canon}\n")).unwrap();
        assert!(games_jsonl_equiv(a.to_str().unwrap(), b.to_str().unwrap()));

        // Different network hash must fail
        let line_wrong_sha = format!(
            r#"{{"deal":1,"decks":["a","b"],"first":0,"game":1,"learner":0,"opponent":"cfg:ismcts+net=/work/nets/{OTHER_SHA}.pmnet","result":1,"tag":1,"turns":12,"unit":"u1"}}"#
        );
        std::fs::write(&a, format!("{line_wrong_sha}\n")).unwrap();
        assert!(!games_jsonl_equiv(a.to_str().unwrap(), b.to_str().unwrap()));

        // Different game result must fail
        let line_wrong_res = format!(
            r#"{{"deal":1,"decks":["a","b"],"first":0,"game":1,"learner":0,"opponent":"cfg:ismcts+net=/work/nets/{SHA}.pmnet","result":-1,"tag":1,"turns":12,"unit":"u1"}}"#
        );
        std::fs::write(&a, format!("{line_wrong_res}\n")).unwrap();
        assert!(!games_jsonl_equiv(a.to_str().unwrap(), b.to_str().unwrap()));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn retries_transient_http_errors_only() {
        assert!(!is_permanent_http_err("w.ent_rel_type.u8: 500 Internal Server Error"));
        assert!(!is_permanent_http_err("/units/u1/uploads: 502 Bad Gateway"));
        assert!(!is_permanent_http_err("/units/u1/uploads: 429 Too Many Requests"));
        assert!(!is_permanent_http_err("/units/u1/uploads: 408 Request Timeout"));
        assert!(!is_permanent_http_err("/units/u1/uploads: error decoding response body"));
        assert!(is_permanent_http_err("/units/u1/complete: 409 Conflict"));
        assert!(is_permanent_http_err("/units/u1/complete: 400 Bad Request"));
        assert!(is_permanent_http_err("/hello: 401 Unauthorized"));
    }
}
