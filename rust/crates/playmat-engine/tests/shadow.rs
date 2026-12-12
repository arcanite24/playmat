//! Replays the shadow games in `$PLAYMAT_SHADOW` (default `shadow/` in this crate) and checks each matches Java's
//! trace. Games with cards the engine doesn't have, or that Java didn't finish (timeouts, errors), are skipped.
//! The games checked in here must all match; for a folder named by `$PLAYMAT_SHADOW` the test reports and passes,
//! unless `PLAYMAT_SHADOW_STRICT=1`.

use playmat_engine::replay::{replay, ShadowGame};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

/// What one game's replay came to: its line in the report, and whether it failed
struct Outcome {
    name: String,
    line: String,
    matched: bool,
    skipped: bool,
}

#[test]
fn shadow_games_match_java() {
    let named = std::env::var("PLAYMAT_SHADOW").ok();
    let strict = named.is_none() || std::env::var("PLAYMAT_SHADOW_STRICT").map(|v| v == "1").unwrap_or(false);
    let dir = named.map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("shadow"));
    let mut files = Vec::new();
    collect(&dir, &mut files);
    files.sort();
    // the games are independent: each core takes the next one until none are left, and the report keeps file order
    let next = AtomicUsize::new(0);
    // as many threads as cores, or RUST_TEST_THREADS when it's set (as the test harness reads it)
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let threads = std::env::var("RUST_TEST_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(cores);
    let threads = threads.clamp(1, files.len().max(1));
    let mut outcomes: Vec<(usize, Outcome)> = std::thread::scope(|scope| {
        let workers: Vec<_> = (0..threads)
            .map(|_| {
                scope.spawn(|| {
                    let db = playmat_engine::cards();
                    let mut done = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        let Some(f) = files.get(i) else { break };
                        done.push((i, check(&dir, f, &db)));
                    }
                    done
                })
            })
            .collect();
        workers.into_iter().flat_map(|w| w.join().unwrap()).collect()
    });
    outcomes.sort_by_key(|(i, _)| *i);
    let (mut matched, mut skipped, mut failed) = (0, 0, Vec::new());
    for (_, o) in outcomes {
        if !o.line.is_empty() {
            eprintln!("{}", o.line);
        }
        if o.skipped {
            skipped += 1;
        } else if o.matched {
            matched += 1;
        } else {
            failed.push(o.name);
        }
    }
    eprintln!("{} match, {} differ, {} skipped", matched, failed.len(), skipped);
    if strict {
        assert!(failed.is_empty(), "games that differ from Java: {:?}", failed);
    }
}

/// Replays one shadow game against Java's trace.
fn check(dir: &Path, f: &Path, db: &playmat_engine::card::CardDb) -> Outcome {
    let shadow = ShadowGame::parse(&std::fs::read_to_string(f).unwrap()).unwrap();
    let name = f.strip_prefix(dir).unwrap_or(f).display().to_string();
    let missing: Vec<String> = shadow.card_names().into_iter().filter(|n| db.get(n).is_none()).collect();
    let mut line = String::new();
    if !missing.is_empty() && std::env::var("PLAYMAT_SHADOW_MISSING").is_ok() {
        line = format!("{name}: missing {missing:?}");
    }
    if !missing.is_empty() || shadow.result == "timeout" || shadow.result.starts_with("error") {
        return Outcome { name, line, matched: false, skipped: true };
    }
    // an engine panic fails that game and the rest are still replayed
    let Ok(report) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| replay(&shadow, db))) else {
        let line = format!("{name}: 0 of 0 entries match, 0 answers used\nthe engine panicked\n");
        return Outcome { name, line, matched: false, skipped: false };
    };
    if report.complete() {
        let line = format!("{}: matches ({} entries, {} answers)", name, report.entries, report.answers);
        Outcome { name, line, matched: true, skipped: false }
    } else {
        let line = format!(
            "{}: {} of {} entries match, {} answers used\n{}\n",
            name,
            report.matched,
            report.entries,
            report.answers,
            report.failure.clone().unwrap_or_default()
        );
        Outcome { name, line, matched: false, skipped: false }
    }
}

/// The `.json` files in a folder and its subfolders.
fn collect(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            collect(&p, out);
        } else if p.extension().map(|x| x == "json").unwrap_or(false) {
            out.push(p);
        }
    }
}
