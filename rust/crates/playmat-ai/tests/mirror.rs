//! The shadow games checked in, played through the mirror as Java would send them, with seat 1 as the AI's seat
//! following Java's recorded answers: every answer must go back to Java naming what Java chose, and the copy must
//! stay in step with Java's trace to the end.

use playmat_ai::mirror;
use playmat_engine::card::CardDb;
use playmat_engine::replay::ShadowGame;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

#[test]
fn shadow_games_play_through_the_mirror() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../playmat-engine/shadow");
    let mut files = Vec::new();
    for tier in std::fs::read_dir(&dir).unwrap().flatten() {
        for f in std::fs::read_dir(tier.path()).into_iter().flatten().flatten() {
            if f.path().extension().is_some_and(|e| e == "json") {
                files.push(f.path());
            }
        }
    }
    files.sort();
    // the games are independent: each core takes the next one until none are left
    let next = AtomicUsize::new(0);
    // as many threads as cores, or RUST_TEST_THREADS when it's set (as the test harness reads it)
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(cores);
    let threads = threads.clamp(1, files.len().max(1));
    let mut results: Vec<(usize, Option<String>)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let db = playmat_engine::cards();
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(f) = files.get(i) else { break };
                        if let Some(result) = check(&dir, f, &db) {
                            done.push((i, result));
                        }
                    }
                    done
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    results.sort_by_key(|(i, _)| *i);
    let checked = results.len();
    let failed: Vec<String> = results.into_iter().filter_map(|(_, failure)| failure).collect();
    assert!(checked > 100, "only {checked} games checked");
    assert!(failed.is_empty(), "{} of {checked} games left the mirror:\n{}", failed.len(), failed.join("\n"));
}

/// Plays one shadow game through the mirror: None when it isn't checked (cards the engine doesn't have, a Java
/// timeout), else what went wrong, if anything.
fn check(dir: &Path, f: &Path, db: &CardDb) -> Option<Option<String>> {
    let text = std::fs::read_to_string(f).unwrap();
    let shadow = ShadowGame::parse(&text).unwrap();
    if shadow.card_names().iter().any(|n| db.get(n).is_none()) || shadow.result == "timeout" {
        return None;
    }
    let raw: Value = serde_json::from_str(&text).unwrap();
    let mut lines = vec![json!({"type": "start", "seat": 1, "start": raw["start"]}).to_string()];
    let mut t = 0;
    let first = shadow.start.decision;
    for k in first..shadow.decisions.len() {
        while t < shadow.trace.len() && shadow.trace[t].decision.is_some_and(|d| d <= k) {
            lines.push(json!({"type": "trace", "fp": shadow.trace[t].fp}).to_string());
            t += 1;
        }
        let d = &raw["decisions"][k];
        let asked = shadow.questions.get(k).map(String::as_str).unwrap_or("");
        if shadow.decisions[k].seat == 1 {
            if asked.is_empty() {
                lines.push(json!({"type": "ask", "follow": d}).to_string());
            } else {
                lines.push(json!({"type": "ask", "asked": asked, "follow": d}).to_string());
            }
        } else {
            let mut m = d.clone();
            m["type"] = json!("decision");
            if !asked.is_empty() {
                m["asked"] = json!(asked);
            }
            lines.push(m.to_string());
        }
    }
    for e in &shadow.trace[t..] {
        lines.push(json!({"type": "trace", "fp": e.fp}).to_string());
    }
    lines.push(json!({"type": "end"}).to_string());
    let input = lines.join("\n");
    let mut out = Vec::new();
    let result = mirror::run(db, input.as_bytes(), &mut out);
    let out = String::from_utf8(out).unwrap();
    let name = f.strip_prefix(dir).unwrap().display().to_string();
    if let Err(e) = result {
        return Some(Some(format!("{name}: {e}")));
    }
    if out.contains("\"diverged\"") {
        return Some(Some(format!("{name}: {}", out.lines().last().unwrap_or(""))));
    }
    Some(None)
}
