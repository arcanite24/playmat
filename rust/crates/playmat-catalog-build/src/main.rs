//! Pure-Rust CLI builder for `catalog.sqlite` v5 (replaces `Mage.Server` `CatalogExport.java`).
//!
//! Usage:
//!   playmat-catalog-build --scryfall default-cards.json --cards rust/crates/playmat-engine/cards/cards.json \
//!       --data data --out catalog.sqlite

mod cards;
mod data;
mod db;
mod enums;

use anyhow::{Context, Result};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process;
use std::time::Instant;

struct Cli {
    scryfall: Option<PathBuf>,
    cards: Option<PathBuf>,
    data_dir: PathBuf,
    out: PathBuf,
    as_of: Option<(i32, u32, u32)>,
}

fn parse_cli() -> Result<Cli> {
    let mut scryfall = None;
    let mut cards = None;
    let mut data_dir = PathBuf::from("data");
    let mut out = PathBuf::from("catalog.sqlite");
    let mut as_of = None;

    let mut it = env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--scryfall" => {
                let p = it.next().context("--scryfall requires a path")?;
                scryfall = Some(PathBuf::from(p));
            }
            "--cards" => {
                let p = it.next().context("--cards requires a path")?;
                cards = Some(PathBuf::from(p));
            }
            "--data" => {
                let p = it.next().context("--data requires a directory path")?;
                data_dir = PathBuf::from(p);
            }
            "--out" => {
                let p = it.next().context("--out requires a file path")?;
                out = PathBuf::from(p);
            }
            "--as-of" => {
                let s = it.next().context("--as-of requires YYYY-MM-DD")?;
                as_of = Some(data::parse_iso_date(&s)?);
            }
            "-h" | "--help" => {
                println!(
                    "Usage: playmat-catalog-build [--scryfall <bulk.json>] [--cards <cards.json>] \
                     [--data <data-dir>] [--out <catalog.sqlite>] [--as-of YYYY-MM-DD]\n\
                     \n\
                     Builds a catalog.sqlite v5 database compatible with playmat-platform."
                );
                process::exit(0);
            }
            other => anyhow::bail!("unknown argument: {other}"),
        }
    }

    if scryfall.is_none() && cards.is_none() {
        let default_cards = PathBuf::from("rust/crates/playmat-engine/cards/cards.json");
        if default_cards.is_file() {
            cards = Some(default_cards);
        } else {
            anyhow::bail!("provide at least one of --scryfall <path> or --cards <path>");
        }
    }

    Ok(Cli { scryfall, cards, data_dir, out, as_of })
}

fn fnv1a_file_fingerprint(path: Option<&Path>) -> Result<String> {
    let Some(path) = path else {
        return Ok("none".to_string());
    };
    let meta = fs::metadata(path).with_context(|| format!("stat {}", path.display()))?;
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    Ok(format!("{:x}_{:x}", meta.len(), mtime))
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = parse_cli()?;
    let started = Instant::now();
    let as_of = cli.as_of.unwrap_or_else(data::today_utc_ymd);

    let declarative = data::DeclarativeData::load(&cli.data_dir, as_of)
        .with_context(|| format!("loading declarative data from {}", cli.data_dir.display()))?;
    let records = cards::load_printings(cli.scryfall.as_deref(), cli.cards.as_deref())?;

    let scryfall_fp = fnv1a_file_fingerprint(cli.scryfall.as_deref())?;
    let cards_fp = fnv1a_file_fingerprint(cli.cards.as_deref())?;
    let stamp = format!("{}:{}:{}:{}", db::CATALOG_VERSION, scryfall_fp, cards_fp, declarative.digest());

    if let Some(parent) = cli.out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent).with_context(|| format!("creating {}", parent.display()))?;
        }
    }

    let tmp_path = cli.out.with_extension("sqlite.tmp");
    if tmp_path.exists() {
        fs::remove_file(&tmp_path).with_context(|| format!("removing stale {}", tmp_path.display()))?;
    }

    let count = db::write_catalog(&tmp_path, &records, &declarative, &stamp).await?;
    fs::rename(&tmp_path, &cli.out)
        .with_context(|| format!("moving {} to {}", tmp_path.display(), cli.out.display()))?;

    eprintln!(
        "Built {} ({} printings, {} sets, {} formats, {} cubes) in {} ms",
        cli.out.display(),
        count,
        declarative.sets.len(),
        declarative.formats.len(),
        declarative.cubes.len(),
        started.elapsed().as_millis()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use sqlx::Row;

    #[tokio::test]
    async fn a_second_half_does_not_hide_the_card_of_that_name() {
        let dir = env::temp_dir().join(format!("playmat-catalog-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let card = |name: &str, layout: &str, set: &str, number: &str, faces: serde_json::Value| {
            serde_json::json!({
                "name": name, "lang": "en", "layout": layout, "set": set, "collector_number": number,
                "rarity": "rare", "cmc": 1.0, "mana_cost": "{W}", "type_line": "Instant", "oracle_text": "",
                "colors": ["W"], "color_identity": ["W"], "keywords": [], "card_faces": faces
            })
        };
        let face = |name: &str| serde_json::json!({"name": name, "mana_cost": "{W}", "type_line": "Instant", "oracle_text": ""});
        let pair = |front: &str, back: &str| serde_json::json!([face(front), face(back)]);
        let both = "Emeritus of Truce // Swords to Plowshares";
        let other = "Honorbound Page // Forum's Favor";
        let scryfall_path = dir.join("scryfall.json");
        let printings = serde_json::json!([
            card(both, "prepare", "fdn", "13", pair("Emeritus of Truce", "Swords to Plowshares")),
            card(other, "prepare", "fdn", "19", pair("Honorbound Page", "Forum's Favor")),
            card("Swords to Plowshares", "normal", "ice", "54", serde_json::json!([])),
        ]);
        fs::write(&scryfall_path, printings.to_string()).unwrap();
        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let declarative = data::DeclarativeData::load(&repo_root.join("data"), (2025, 1, 1)).unwrap();
        let records = cards::load_printings(Some(&scryfall_path), None).unwrap();
        let out_db = dir.join("catalog.sqlite");
        db::write_catalog(&out_db, &records, &declarative, "test").await.unwrap();
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&out_db).read_only(true))
            .await
            .unwrap();
        for (query, found) in
            [("swords to plowshares", "Swords to Plowshares"), ("emeritus of truce", both), ("forum's favor", other)]
        {
            let names: Vec<String> = sqlx::query_scalar(
                "SELECT DISTINCT p.name FROM names n JOIN printings p ON p.id = n.printing \
                 WHERE n.query = ? AND n.kind IN (0, 2)",
            )
            .bind(query)
            .fetch_all(&pool)
            .await
            .unwrap();
            assert_eq!(names, [found], "{query}");
        }
        pool.close().await;
        fs::remove_dir_all(&dir).unwrap();
    }

    #[tokio::test]
    async fn builds_valid_v5_catalog_schema() {
        let dir = env::temp_dir().join(format!("playmat-catalog-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        let scryfall_path = dir.join("scryfall.json");
        fs::write(
            &scryfall_path,
            r#"[
              {
                "name": "Lightning Bolt",
                "lang": "en",
                "layout": "normal",
                "set": "fdn",
                "collector_number": "188",
                "rarity": "common",
                "cmc": 1.0,
                "mana_cost": "{R}",
                "type_line": "Instant",
                "oracle_text": "Lightning Bolt deals 3 damage to any target.",
                "colors": ["R"],
                "color_identity": ["R"],
                "keywords": []
              },
              {
                "name": "Plains",
                "lang": "en",
                "layout": "normal",
                "set": "fdn",
                "collector_number": "272",
                "rarity": "common",
                "cmc": 0.0,
                "mana_cost": "",
                "type_line": "Basic Land \u2014 Plains",
                "oracle_text": "({T}: Add {W}.)",
                "colors": [],
                "color_identity": ["W"],
                "keywords": []
              }
            ]"#,
        )
        .unwrap();

        let repo_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(Path::parent)
            .and_then(Path::parent)
            .unwrap()
            .to_path_buf();
        let declarative = data::DeclarativeData::load(&repo_root.join("data"), (2025, 1, 1)).unwrap();
        let records = cards::load_printings(Some(&scryfall_path), None).unwrap();
        assert_eq!(records.len(), 2);

        let out_db = dir.join("catalog.sqlite");
        let stamp = format!("{}:test:none:{}", db::CATALOG_VERSION, declarative.digest());
        let written = db::write_catalog(&out_db, &records, &declarative, &stamp).await.unwrap();
        assert_eq!(written, 2);

        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(SqliteConnectOptions::new().filename(&out_db).read_only(true))
            .await
            .unwrap();
        let tables: Vec<String> = sqlx::query("SELECT name FROM sqlite_master WHERE type='table' ORDER BY name")
            .fetch_all(&pool)
            .await
            .unwrap()
            .into_iter()
            .map(|r| r.get(0))
            .collect();
        for expected in [
            "booster_sets",
            "brackets",
            "cards",
            "cubes",
            "enums",
            "exact",
            "format_cards",
            "format_sets",
            "formats",
            "meta",
            "names",
            "printings",
            "results",
            "sets",
        ] {
            assert!(tables.iter().any(|t| t == expected), "missing table {expected}");
        }
        pool.close().await;
        let _ = fs::remove_dir_all(&dir);
    }
}
