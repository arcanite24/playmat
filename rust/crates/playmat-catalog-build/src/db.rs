//! Writes the `catalog.sqlite` v5 database matching `CatalogExport.java` and `playmat-platform`.

use crate::cards::{build_dictionary, compress_view, PrintingRecord};
use crate::data::{BoosterSetDef, DeclarativeData};
use crate::enums::{CARD_TYPES, RARITIES, SUB_TYPES, SUPER_TYPES};
use anyhow::Result;
use serde_json::json;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

pub const CATALOG_VERSION: &str = "5";

const DDL: &[&str] = &[
    "CREATE TABLE meta (key TEXT PRIMARY KEY, value BLOB NOT NULL)",
    "CREATE TABLE printings (id INTEGER PRIMARY KEY, set_code TEXT NOT NULL, card_number TEXT NOT NULL, \
     name TEXT NOT NULL, view BLOB NOT NULL, rarity TEXT NOT NULL, extra_deck INTEGER NOT NULL, \
     mass_land_destruction INTEGER NOT NULL, extra_turn INTEGER NOT NULL, \
     identity INTEGER NOT NULL, commander_flags INTEGER NOT NULL)",
    "CREATE TABLE exact (set_code TEXT NOT NULL, card_number TEXT NOT NULL, printing INTEGER NOT NULL, \
     PRIMARY KEY (set_code, card_number))",
    "CREATE TABLE names (query TEXT NOT NULL, kind INTEGER NOT NULL, position INTEGER NOT NULL, \
     printing INTEGER NOT NULL, PRIMARY KEY (query, kind, position))",
    "CREATE TABLE sets (code TEXT PRIMARY KEY, standard_legal INTEGER NOT NULL, release_date INTEGER NOT NULL)",
    "CREATE TABLE results (method TEXT PRIMARY KEY, json TEXT NOT NULL)",
    "CREATE TABLE cards (ord INTEGER PRIMARY KEY, printing INTEGER NOT NULL, name_rank INTEGER NOT NULL, \
     name TEXT NOT NULL, set_code TEXT NOT NULL, card_number TEXT NOT NULL, card_number_int INTEGER NOT NULL, \
     rarity TEXT NOT NULL, types TEXT, subtypes TEXT, supertypes TEXT, mana_value INTEGER NOT NULL, \
     colors INTEGER NOT NULL, identity INTEGER NOT NULL, various_art INTEGER NOT NULL, \
     double_faced INTEGER NOT NULL, modal_double_faced INTEGER NOT NULL, \
     search_names TEXT NOT NULL, search_rules TEXT NOT NULL, search_types TEXT NOT NULL)",
    "CREATE TABLE enums (kind TEXT NOT NULL, position INTEGER NOT NULL, name TEXT NOT NULL, \
     text TEXT NOT NULL, include_in_search INTEGER NOT NULL, PRIMARY KEY (kind, position))",
    "CREATE TABLE format_sets (format TEXT NOT NULL, position INTEGER NOT NULL, set_code TEXT NOT NULL, \
     PRIMARY KEY (format, position))",
    "CREATE TABLE formats (name TEXT PRIMARY KEY, plain INTEGER NOT NULL, title TEXT, \
     short_name TEXT, deck_min INTEGER, sideboard_min INTEGER)",
    "CREATE TABLE format_cards (format TEXT NOT NULL, list TEXT NOT NULL, position INTEGER NOT NULL, \
     name TEXT NOT NULL, PRIMARY KEY (format, list, position))",
    "CREATE TABLE brackets (list TEXT NOT NULL, value TEXT NOT NULL, PRIMARY KEY (list, value))",
    "CREATE TABLE booster_sets (code TEXT PRIMARY KEY, name TEXT NOT NULL, has_boosters INTEGER NOT NULL, \
     num_common INTEGER NOT NULL, num_uncommon INTEGER NOT NULL, num_rare INTEGER NOT NULL, \
     num_land INTEGER NOT NULL, ratio_mythic REAL NOT NULL, has_basic_lands INTEGER NOT NULL)",
    "CREATE TABLE cubes (name TEXT PRIMARY KEY, cards_json TEXT NOT NULL)",
];

pub async fn write_catalog(
    path: &Path,
    records: &[PrintingRecord],
    data: &DeclarativeData,
    stamp: &str,
) -> Result<usize> {
    let options = SqliteConnectOptions::new().filename(path).create_if_missing(true);
    let pool = SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;

    sqlx::query("PRAGMA journal_mode = OFF").execute(&pool).await?;
    sqlx::query("PRAGMA synchronous = OFF").execute(&pool).await?;
    for stmt in DDL {
        sqlx::query(stmt).execute(&pool).await?;
    }

    let dictionary = build_dictionary(records);
    let mut tx = pool.begin().await?;

    // Track printing ids (1-based) and snow basic land sets while inserting printings.
    let mut printing_ids: Vec<i64> = Vec::with_capacity(records.len());
    let mut seen_printing: HashMap<(String, String, String), i64> = HashMap::with_capacity(records.len());
    let mut snow_basic_sets: HashSet<String> = HashSet::new();
    let mut extra_set_codes: HashSet<String> = HashSet::new();
    let mut next_id: i64 = 1;

    for rec in records {
        if rec.super_types.iter().any(|s| s == "SNOW")
            && rec.super_types.iter().any(|s| s == "BASIC")
            && rec.card_types.iter().any(|c| c == "LAND")
        {
            snow_basic_sets.insert(rec.set_code.to_ascii_uppercase());
        }
        if !data.sets_by_code.contains_key(&rec.set_code.to_ascii_uppercase()) {
            extra_set_codes.insert(rec.set_code.clone());
        }

        let key = (rec.set_code.clone(), rec.card_number.clone(), rec.name.clone());
        let id = if let Some(&existing) = seen_printing.get(&key) {
            existing
        } else {
            let id = next_id;
            next_id += 1;
            seen_printing.insert(key, id);
            let compressed = compress_view(&rec.view_json, &dictionary)?;
            sqlx::query("INSERT INTO printings VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
                .bind(id)
                .bind(&rec.set_code)
                .bind(&rec.card_number)
                .bind(&rec.name)
                .bind(compressed.as_slice())
                .bind(&rec.rarity)
                .bind(if rec.extra_deck { 1i64 } else { 0i64 })
                .bind(if rec.mass_land_destruction { 1i64 } else { 0i64 })
                .bind(if rec.extra_turn { 1i64 } else { 0i64 })
                .bind(rec.identity as i64)
                .bind(rec.commander_flags as i64)
                .execute(&mut *tx)
                .await?;
            id
        };
        printing_ids.push(id);
    }

    // exact: (lower(set_code), lower(card_number)) -> printing id
    for (rec, &pid) in records.iter().zip(&printing_ids) {
        sqlx::query("INSERT OR IGNORE INTO exact VALUES (?, ?, ?)")
            .bind(rec.set_code.to_ascii_lowercase())
            .bind(rec.card_number.to_ascii_lowercase())
            .bind(pid)
            .execute(&mut *tx)
            .await?;
    }

    // names: kind 0 = all matching printings, kind 1 = exact-named printings, kind 2 = preferred printing
    let mut by_any_name: BTreeMap<String, Vec<(i64, String)>> = BTreeMap::new();
    let mut by_exact_name: BTreeMap<String, Vec<i64>> = BTreeMap::new();
    for (rec, &pid) in records.iter().zip(&printing_ids) {
        push_unique_id(by_exact_name.entry(rec.name.to_ascii_lowercase()).or_default(), pid);
    }
    for (rec, &pid) in records.iter().zip(&printing_ids) {
        let lower_name = rec.name.to_ascii_lowercase();
        let front = lower_name.split(" // ").next().unwrap_or_default().to_string();
        push_unique_pair(by_any_name.entry(lower_name).or_default(), pid, &rec.set_code);
        for alt in &rec.alt_names {
            let lower_alt = alt.to_ascii_lowercase();
            // a second half named as a card of its own is that card: "Swords to Plowshares" isn't
            // "Emeritus of Truce // Swords to Plowshares" (Java's findCards tries the card's own name first)
            if lower_alt != front && by_exact_name.contains_key(&lower_alt) {
                continue;
            }
            push_unique_pair(by_any_name.entry(lower_alt).or_default(), pid, &rec.set_code);
        }
    }

    for (query, list) in &by_any_name {
        for (pos, (pid, _)) in list.iter().enumerate() {
            sqlx::query("INSERT INTO names VALUES (?, ?, ?, ?)")
                .bind(query)
                .bind(0i64)
                .bind(pos as i64)
                .bind(*pid)
                .execute(&mut *tx)
                .await?;
        }
        if let Some(pref) = pick_preferred(list, &data.sets_by_code) {
            sqlx::query("INSERT INTO names VALUES (?, ?, ?, ?)")
                .bind(query)
                .bind(2i64)
                .bind(0i64)
                .bind(pref)
                .execute(&mut *tx)
                .await?;
        }
    }
    for (query, list) in &by_exact_name {
        for (pos, pid) in list.iter().enumerate() {
            sqlx::query("INSERT INTO names VALUES (?, ?, ?, ?)")
                .bind(query)
                .bind(1i64)
                .bind(pos as i64)
                .bind(*pid)
                .execute(&mut *tx)
                .await?;
        }
    }

    // sets: all declarative sets plus any extra set codes referenced by printings
    for set in &data.sets {
        sqlx::query("INSERT OR REPLACE INTO sets VALUES (?, ?, ?)")
            .bind(&set.code)
            .bind(if set.is_standard_legal() { 1i64 } else { 0i64 })
            .bind(set.release_date_millis())
            .execute(&mut *tx)
            .await?;
    }
    for code in &extra_set_codes {
        sqlx::query("INSERT OR IGNORE INTO sets VALUES (?, 0, 0)").bind(code).execute(&mut *tx).await?;
    }

    // cards: ordered rows with precomputed case-insensitive name_rank
    let mut order_by_name: Vec<usize> = (0..records.len()).collect();
    order_by_name.sort_by(|&a, &b| {
        records[a].name.to_ascii_lowercase().cmp(&records[b].name.to_ascii_lowercase()).then_with(|| a.cmp(&b))
    });
    let mut name_rank = vec![0i64; records.len()];
    for (rank, &idx) in order_by_name.iter().enumerate() {
        name_rank[idx] = rank as i64;
    }

    for (ord, (rec, &pid)) in records.iter().zip(&printing_ids).enumerate() {
        let types_col = (!rec.card_types.is_empty()).then(|| rec.card_types.join(","));
        let subtypes_col = (!rec.sub_type_texts.is_empty()).then(|| rec.sub_type_texts.join(","));
        let supertypes_col = (!rec.super_types.is_empty()).then(|| rec.super_types.join(","));
        sqlx::query("INSERT INTO cards VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(ord as i64)
            .bind(pid)
            .bind(name_rank[ord])
            .bind(&rec.name)
            .bind(&rec.set_code)
            .bind(&rec.card_number)
            .bind(rec.card_number_int as i64)
            .bind(&rec.rarity)
            .bind(types_col)
            .bind(subtypes_col)
            .bind(supertypes_col)
            .bind(rec.mana_value as i64)
            .bind(rec.colors as i64)
            .bind(rec.identity as i64)
            .bind(if rec.various_art { 1i64 } else { 0i64 })
            .bind(if rec.double_faced { 1i64 } else { 0i64 })
            .bind(if rec.modal_double_faced { 1i64 } else { 0i64 })
            .bind(&rec.search_names)
            .bind(&rec.search_rules)
            .bind(&rec.search_types)
            .execute(&mut *tx)
            .await?;
    }

    // enums
    for (kind, entries) in
        [("CardType", CARD_TYPES), ("SuperType", SUPER_TYPES), ("SubType", SUB_TYPES), ("Rarity", RARITIES)]
    {
        for (pos, &(name, text, include)) in entries.iter().enumerate() {
            sqlx::query("INSERT INTO enums VALUES (?, ?, ?, ?, ?)")
                .bind(kind)
                .bind(pos as i64)
                .bind(name)
                .bind(text)
                .bind(if include { 1i64 } else { 0i64 })
                .execute(&mut *tx)
                .await?;
        }
    }

    // formats, format_sets, format_cards
    for fmt in &data.formats {
        sqlx::query("INSERT INTO formats VALUES (?, ?, ?, ?, ?, ?)")
            .bind(&fmt.name)
            .bind(if fmt.plain { 1i64 } else { 0i64 })
            .bind(&fmt.title)
            .bind(&fmt.short_name)
            .bind(fmt.deck_min)
            .bind(fmt.sideboard_min)
            .execute(&mut *tx)
            .await?;

        if !fmt.is_constructed {
            continue;
        }
        for (pos, code) in fmt.set_codes.iter().enumerate() {
            sqlx::query("INSERT INTO format_sets VALUES (?, ?, ?)")
                .bind(&fmt.name)
                .bind(pos as i64)
                .bind(code)
                .execute(&mut *tx)
                .await?;
        }
        for (list_name, items) in [
            ("banned", &fmt.banned),
            ("restricted", &fmt.restricted),
            ("single", &fmt.single),
            ("rarity", &fmt.rarities),
            ("banned_commander", &fmt.banned_commander),
            ("banned_partner", &fmt.banned_partner),
            ("banned_companion", &fmt.banned_companion),
        ] {
            for (pos, item) in items.iter().enumerate() {
                sqlx::query("INSERT INTO format_cards VALUES (?, ?, ?, ?)")
                    .bind(&fmt.name)
                    .bind(list_name)
                    .bind(pos as i64)
                    .bind(item)
                    .execute(&mut *tx)
                    .await?;
            }
        }
    }

    // brackets
    for (list_name, values) in [
        ("gameChangers", &data.brackets.game_changers),
        ("fastManaGameChangers", &data.brackets.fast_mana_game_changers),
        ("combos", &data.brackets.combos),
    ] {
        for val in values {
            sqlx::query("INSERT OR IGNORE INTO brackets VALUES (?, ?)")
                .bind(list_name)
                .bind(val)
                .execute(&mut *tx)
                .await?;
        }
    }

    // booster_sets
    for set in &data.sets {
        sqlx::query("INSERT OR REPLACE INTO booster_sets VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)")
            .bind(&set.code)
            .bind(&set.name)
            .bind(if set.has_boosters { 1i64 } else { 0i64 })
            .bind(set.num_common)
            .bind(set.num_uncommon)
            .bind(set.num_rare)
            .bind(set.num_land)
            .bind(set.ratio_mythic)
            .bind(if set.has_basic_lands { 1i64 } else { 0i64 })
            .execute(&mut *tx)
            .await?;
    }

    // cubes
    for cube in &data.cubes {
        let cards_json = serde_json::to_string(&cube.cards)?;
        sqlx::query("INSERT OR REPLACE INTO cubes VALUES (?, ?)")
            .bind(&cube.name)
            .bind(cards_json)
            .execute(&mut *tx)
            .await?;
    }

    // results: precomputed static RPC payloads
    let expansion_sets: Vec<serde_json::Value> = data
        .sets
        .iter()
        .map(|s| {
            let mut obj = json!({
                "setCode": s.code,
                "name": s.name,
                "releaseDate": s.release_date_millis(),
                "type": s.set_type,
                "hasBoosters": s.has_boosters,
                "hasBasicLands": s.has_basic_lands,
            });
            if !s.block_name.is_empty() {
                obj["blockName"] = json!(s.block_name);
            }
            obj
        })
        .collect();

    let mut basic_sets: Vec<&BoosterSetDef> = data.sets.iter().filter(|s| s.has_basic_lands).collect();
    basic_sets.sort_by(|a, b| b.release_date_millis().cmp(&a.release_date_millis()).then_with(|| a.code.cmp(&b.code)));
    let basic_land_sets: Vec<serde_json::Value> = basic_sets
        .into_iter()
        .map(|s| {
            let mut obj = json!({
                "setCode": s.code,
                "name": s.name,
                "releaseDate": s.release_date_millis(),
                "type": s.set_type,
                "hasBoosters": s.has_boosters,
                "hasBasicLands": s.has_basic_lands,
                "hasSnowBasics": snow_basic_sets.contains(&s.code.to_ascii_uppercase()),
            });
            if !s.block_name.is_empty() {
                obj["blockName"] = json!(s.block_name);
            }
            obj
        })
        .collect();

    let deck_types: Vec<&str> = data.formats.iter().map(|f| f.name.as_str()).collect();
    let draft_cubes: Vec<&str> = data.cubes.iter().map(|c| c.name.as_str()).collect();

    for (method, payload) in [
        ("getExpansionSets", serde_json::to_string(&expansion_sets)?),
        ("getBasicLandSets", serde_json::to_string(&basic_land_sets)?),
        ("getDeckTypes", serde_json::to_string(&deck_types)?),
        ("getDraftCubes", serde_json::to_string(&draft_cubes)?),
    ] {
        sqlx::query("INSERT INTO results VALUES (?, ?)").bind(method).bind(payload).execute(&mut *tx).await?;
    }

    // meta
    let exported_at = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0).to_string();
    sqlx::query("INSERT INTO meta VALUES (?, ?)").bind("stamp").bind(stamp.as_bytes()).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO meta VALUES (?, ?)")
        .bind("exportedAt")
        .bind(exported_at.as_bytes())
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO meta VALUES (?, ?)")
        .bind("viewDictionary")
        .bind(dictionary.as_slice())
        .execute(&mut *tx)
        .await?;

    tx.commit().await?;
    pool.close().await;
    Ok((next_id - 1) as usize)
}

fn push_unique_pair(list: &mut Vec<(i64, String)>, id: i64, set_code: &str) {
    if !list.iter().any(|(existing, _)| *existing == id) {
        list.push((id, set_code.to_string()));
    }
}

fn push_unique_id(list: &mut Vec<i64>, id: i64) {
    if !list.contains(&id) {
        list.push(id);
    }
}

/// Picks the preferred printing matching `CardRepository.findPreferredCoreExpansionCard`:
/// newest standard-legal set printing, else newest set printing, else first printing.
fn pick_preferred(cards: &[(i64, String)], sets: &BTreeMap<String, BoosterSetDef>) -> Option<i64> {
    let mut last_release: Option<i64> = None;
    let mut last_expansion: Option<i64> = None;
    let mut chosen: Option<i64> = None;
    for (id, set_code) in cards {
        let Some(set) = sets.get(&set_code.to_ascii_uppercase()) else {
            continue;
        };
        let release = set.release_date_millis();
        if set.is_standard_legal() && last_expansion.is_none_or(|d| release > d) {
            chosen = Some(*id);
            last_expansion = Some(release);
        }
        if last_expansion.is_none() && last_release.is_none_or(|d| release > d) {
            chosen = Some(*id);
            last_release = Some(release);
        }
    }
    chosen.or_else(|| cards.first().map(|(id, _)| *id))
}
