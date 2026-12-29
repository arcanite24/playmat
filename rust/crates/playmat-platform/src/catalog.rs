//! The card catalog (docs/rust/Catalog.md): card views, set lists and the lookups `lookupCards` makes, read from the
//! SQLite file the Java server exports (`CatalogExport`). It answers as `CardSearchService` does, step for step.

use flate2::{Decompress, FlushDecompress, Status};
use serde_json::Value;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePool, SqlitePoolOptions};
use sqlx::Row;
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::{Arc, OnceLock, RwLock};

const COMMANDER_SHOP_SETS: &[&str] = &["CMR", "BBD"];
const MASTERS_SHOP_SETS: &[&str] = &["MH3", "MH2", "2X2", "DMR", "RVR", "LTR"];
const BASIC_LAND_NAMES: &[&str] = &[
    "Plains",
    "Island",
    "Swamp",
    "Mountain",
    "Forest",
    "Wastes",
    "Snow-Covered Plains",
    "Snow-Covered Island",
    "Snow-Covered Swamp",
    "Snow-Covered Mountain",
    "Snow-Covered Forest",
    "Snow-Covered Wastes",
];

/// Cached Career shop set entry (`CareerService.shop()`).
#[derive(Clone, Debug)]
pub struct ShopSetInfo {
    pub set_code: String,
    pub name: String,
    pub release_date_str: String,
    pub release_date_ms: i64,
    pub category: &'static str,
    pub cover: Option<Value>,
}

/// the export format this reads (`CatalogExport.VERSION`)
pub const VERSION: &str = "5";
const COMPAT_VERSIONS: [&str; 2] = ["3", "4"];
/// `CardSearchService.MAX_LOOKUP`
pub const MAX_LOOKUP: usize = 500;

struct Set {
    code: String,
    standard_legal: bool,
    release_date: i64,
}

pub struct Catalog {
    pool: SqlitePool,
    dictionary: Vec<u8>,
    /// by code, as `ExpansionRepository.getSetByCode` finds them (ignoring case)
    sets: HashMap<String, Set>,
    expansion_sets: Value,
    basic_land_sets: Value,
    /// the card rows, for `searchCards`
    cards: crate::search::Cards,
    /// the formats' rules, for `deckValidate`
    formats: crate::validate::Formats,
    /// whether `printings` has the v4 `identity` and `commander_flags` columns
    has_commander_cols: bool,
    /// Optional set of card names implemented in `playmat-engine` (wired by `playmat-gateway`).
    engine_cards: RwLock<Option<Arc<HashSet<String>>>>,
    shop_sets_cache: OnceLock<Vec<ShopSetInfo>>,
    pub stamp: String,
    pub printings: u64,
}

/// One deck entry of `lookupCards` (`DeckCardInfo`).
#[derive(Debug, Default)]
pub struct Entry {
    pub name: Option<String>,
    pub set_code: Option<String>,
    pub number: Option<String>,
}

impl Entry {
    /// as Gson reads one: fields that aren't text count as missing
    pub fn from_json(value: &Value) -> Option<Entry> {
        let object = value.as_object()?;
        let text = |key: &str| object.get(key).and_then(Value::as_str).map(str::to_string);
        Some(Entry { name: text("cardName"), set_code: text("setCode"), number: text("cardNumber") })
    }
}

/// the database compares text ignoring case (`IGNORECASE=TRUE`), so the export's keys are lower case
fn lower(text: &str) -> String {
    text.to_lowercase()
}

impl Catalog {
    pub async fn open(path: &Path) -> anyhow::Result<Catalog> {
        let options = SqliteConnectOptions::new().filename(path).read_only(true).immutable(true);
        let pool = SqlitePoolOptions::new().max_connections(4).connect_with(options).await?;
        let meta: HashMap<String, Vec<u8>> = sqlx::query("SELECT key, value FROM meta")
            .fetch_all(&pool)
            .await?
            .into_iter()
            .map(|row| (row.get::<String, _>(0), row.get::<Vec<u8>, _>(1)))
            .collect();
        let text = |key: &str| meta.get(key).map(|v| String::from_utf8_lossy(v).into_owned()).unwrap_or_default();
        let stamp = text("stamp");
        let ver = stamp.split(':').next();
        if ver != Some(VERSION) && !ver.is_some_and(|v| COMPAT_VERSIONS.contains(&v)) {
            anyhow::bail!("catalog format {stamp:?}, this reads {VERSION} or {COMPAT_VERSIONS:?}");
        }
        let has_commander_cols = sqlx::query("PRAGMA table_info(printings)")
            .fetch_all(&pool)
            .await?
            .iter()
            .any(|row| row.get::<String, _>(1) == "commander_flags");
        let dictionary = meta.get("viewDictionary").cloned().unwrap_or_default();
        let sets = sqlx::query("SELECT code, standard_legal, release_date FROM sets")
            .fetch_all(&pool)
            .await?
            .into_iter()
            .map(|row| {
                let code: String = row.get(0);
                (lower(&code), Set { code, standard_legal: row.get::<i64, _>(1) != 0, release_date: row.get(2) })
            })
            .collect();
        let result = |method: &'static str| {
            let pool = pool.clone();
            async move {
                let json: String = sqlx::query_scalar("SELECT json FROM results WHERE method = ?")
                    .bind(method)
                    .fetch_one(&pool)
                    .await?;
                anyhow::Ok(serde_json::from_str::<Value>(&json)?)
            }
        };
        let expansion_sets = result("getExpansionSets").await?;
        let basic_land_sets = result("getBasicLandSets").await?;
        let printings: i64 = sqlx::query_scalar("SELECT count(*) FROM printings").fetch_one(&pool).await?;
        let cards = crate::search::Cards::load(&pool).await?;
        let formats = crate::validate::Formats::load(&pool).await?;
        Ok(Catalog {
            pool,
            dictionary,
            sets,
            expansion_sets,
            basic_land_sets,
            cards,
            formats,
            has_commander_cols,
            engine_cards: RwLock::new(None),
            shop_sets_cache: OnceLock::new(),
            stamp,
            printings: printings as u64,
        })
    }

    pub fn set_engine_cards(&self, names: Option<Arc<HashSet<String>>>) {
        *self.engine_cards.write().unwrap() = names;
    }

    pub fn expansion_sets(&self) -> Value {
        self.expansion_sets.clone()
    }

    pub fn basic_land_sets(&self) -> Value {
        self.basic_land_sets.clone()
    }

    pub fn format_set_codes(&self, deck_type: &str) -> &[String] {
        self.formats.set_codes(deck_type)
    }

    /// Returns Career shop booster sets released on or before `now_ms`, newest first,
    /// matching `CareerService.shop()` (EXPANSION/CORE + curated Commander/Masters sets with boosters).
    pub async fn shop_sets(&self, now_ms: i64) -> Vec<ShopSetInfo> {
        if let Some(cached) = self.shop_sets_cache.get() {
            return cached.iter().filter(|s| s.release_date_ms <= now_ms).cloned().collect();
        }
        let mut eligible: Vec<ShopSetInfo> = Vec::new();
        let mut codes_lower: HashSet<String> = HashSet::new();
        if let Value::Array(arr) = &self.expansion_sets {
            for entry in arr {
                if !entry.get("hasBoosters").and_then(Value::as_bool).unwrap_or(false) {
                    continue;
                }
                let Some(code) = entry.get("setCode").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let set_type = entry.get("type").and_then(Value::as_str).unwrap_or("");
                let is_commander = COMMANDER_SHOP_SETS.contains(&code);
                let is_masters = MASTERS_SHOP_SETS.contains(&code);
                if set_type != "EXPANSION" && set_type != "CORE" && !is_commander && !is_masters {
                    continue;
                }
                let Some(release_ms) = entry.get("releaseDate").and_then(Value::as_i64) else {
                    continue;
                };
                let name = entry.get("name").and_then(Value::as_str).unwrap_or(code).to_string();
                let category = if is_commander {
                    "commander"
                } else if is_masters {
                    "masters"
                } else {
                    "standard"
                };
                let (release_date_str, _) = crate::career::utc_day_and_week(release_ms);
                codes_lower.insert(lower(code));
                eligible.push(ShopSetInfo {
                    set_code: code.to_string(),
                    name,
                    release_date_str,
                    release_date_ms: release_ms,
                    category,
                    cover: None,
                });
            }
        }
        // Sort newest first
        eligible.sort_by(|a, b| b.release_date_ms.cmp(&a.release_date_ms).then_with(|| a.set_code.cmp(&b.set_code)));

        // Single query to pick pack cover art per set (`CareerService.pickPackArt`)
        if !eligible.is_empty() {
            let mut best_by_set: HashMap<String, ([i64; 4], Value)> = HashMap::new();
            if let Ok(rows) = sqlx::query(
                "SELECT set_code, name, card_number, card_number_int, rarity, COALESCE(types, ''), COALESCE(supertypes, '') \
                 FROM cards WHERE upper(rarity) IN ('MYTHIC', 'RARE')",
            )
            .fetch_all(&self.pool)
            .await
            {
                for r in rows {
                    let sc: String = r.get(0);
                    let sc_low = lower(&sc);
                    if !codes_lower.contains(&sc_low) {
                        continue;
                    }
                    let cn: String = r.get(2);
                    if cn.is_empty() || !cn.bytes().all(|b| b.is_ascii_digit()) {
                        continue;
                    }
                    let types: String = r.get(5);
                    if types.to_ascii_lowercase().contains("land") {
                        continue;
                    }
                    let supertypes: String = r.get(6);
                    let rarity: String = r.get(4);
                    let cn_int: i64 = r.get(3);
                    let types_low = types.to_ascii_lowercase();
                    let legend = supertypes.to_ascii_lowercase().contains("legendary");
                    let walker = types_low.contains("planeswalker");
                    let creature = types_low.contains("creature");
                    let score = [
                        i64::from(legend && (creature || walker)),
                        i64::from(rarity.eq_ignore_ascii_case("MYTHIC")),
                        i64::from(creature || walker),
                        -cn_int,
                    ];
                    let replace = match best_by_set.get(&sc_low) {
                        None => true,
                        Some((prev, _)) => score > *prev,
                    };
                    if replace {
                        let name: String = r.get(1);
                        best_by_set.insert(
                            sc_low,
                            (
                                score,
                                serde_json::json!({
                                    "name": name,
                                    "setCode": sc,
                                    "cardNumber": cn,
                                }),
                            ),
                        );
                    }
                }
            }
            for item in &mut eligible {
                if let Some((_, cover)) = best_by_set.remove(&lower(&item.set_code)) {
                    item.cover = Some(cover);
                }
            }
        }
        let all = self.shop_sets_cache.get_or_init(|| eligible);
        all.iter().filter(|s| s.release_date_ms <= now_ms).cloned().collect()
    }

    /// Returns `(set_name, distinct non-basic card names)` for `careerSetProgress`.
    pub async fn set_nonbasic_names(&self, set_code: &str) -> Option<(String, Vec<String>)> {
        let mut found: Option<(String, String)> = None;
        if let Value::Array(arr) = &self.expansion_sets {
            for entry in arr {
                if let Some(code) = entry.get("setCode").and_then(Value::as_str) {
                    if code.eq_ignore_ascii_case(set_code) {
                        let name = entry.get("name").and_then(Value::as_str).unwrap_or(code).to_string();
                        found = Some((code.to_string(), name));
                        break;
                    }
                }
            }
        }
        let (canonical_code, set_name) = found?;
        let rows = sqlx::query(
            "SELECT DISTINCT name FROM cards WHERE lower(set_code) = lower(?) AND COALESCE(supertypes, '') NOT LIKE '%Basic%'",
        )
        .bind(&canonical_code)
        .fetch_all(&self.pool)
        .await
        .ok()?;
        let names: Vec<String> = rows
            .into_iter()
            .map(|r| r.get::<String, _>(0))
            .filter(|n| !BASIC_LAND_NAMES.contains(&n.as_str()))
            .collect();
        if names.is_empty() {
            return None;
        }
        Some((set_name, names))
    }

    /// Looks up a single printing `{ name, setCode, cardNumber }` by card name (for Gauntlet commanders/upgrades).
    pub async fn lookup_card_cover(&self, name: &str) -> Option<Value> {
        let row = sqlx::query(
            "SELECT name, set_code, card_number FROM cards WHERE lower(name) = lower(?) ORDER BY name_rank ASC LIMIT 1",
        )
        .bind(name)
        .fetch_optional(&self.pool)
        .await
        .ok()??;
        Some(serde_json::json!({
            "name": row.get::<String, _>(0),
            "setCode": row.get::<String, _>(1),
            "cardNumber": row.get::<String, _>(2),
        }))
    }

    /// Loads mono-colored non-land spells matching a color bit (`W=1, U=2, B=4, R=8, G=16`) for Gauntlet packs.
    pub async fn mono_color_spells(
        &self,
        set_codes: &[&str],
        common_only: bool,
        rares_only: bool,
        color: char,
    ) -> Vec<crate::limited::LimitedCard> {
        let bit: i64 = match color {
            'W' => 1,
            'U' => 2,
            'B' => 4,
            'R' => 8,
            'G' => 16,
            _ => return Vec::new(),
        };
        let mut by_name: HashMap<String, crate::limited::LimitedCard> = HashMap::new();
        for sc in set_codes {
            let mut q = String::from(
                "SELECT name, set_code, card_number, rarity, mana_value, colors, COALESCE(types, '') \
                 FROM cards WHERE lower(set_code) = lower(?) AND colors = ? AND COALESCE(types, '') NOT LIKE '%Land%'",
            );
            if common_only {
                q.push_str(" AND upper(rarity) = 'COMMON'");
            } else if rares_only {
                q.push_str(" AND upper(rarity) IN ('RARE', 'MYTHIC')");
            }
            if let Ok(rows) = sqlx::query(&q).bind(sc).bind(bit).fetch_all(&self.pool).await {
                for r in rows {
                    let name: String = r.get(0);
                    let types: String = r.get(6);
                    let types_low = types.to_ascii_lowercase();
                    by_name.entry(name.clone()).or_insert_with(|| crate::limited::LimitedCard {
                        id: String::new(),
                        name,
                        set_code: r.get(1),
                        card_number: r.get(2),
                        rarity: r.get(3),
                        mana_value: r.get::<i64, _>(4) as i32,
                        colors: r.get::<i64, _>(5) as u8,
                        is_land: types_low.contains("land"),
                        is_creature: types_low.contains("creature"),
                    });
                }
            }
        }
        let mut out: Vec<_> = by_name.into_values().collect();
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// Reads an optional precomputed static RPC response from the catalog `results` table (e.g. `getDeckTypes`, `getDraftCubes`).
    pub async fn static_result(&self, method: &str) -> Option<Value> {
        let json: String = sqlx::query_scalar("SELECT json FROM results WHERE method = ?")
            .bind(method)
            .fetch_optional(&self.pool)
            .await
            .ok()??;
        serde_json::from_str::<Value>(&json).ok()
    }

    /// Loads booster layout metadata and card pool for an expansion set from `catalog.sqlite`.
    pub async fn booster_pool(
        &self,
        set_code: &str,
    ) -> anyhow::Result<(crate::limited::BoosterSetInfo, Vec<crate::limited::LimitedCard>)> {
        let mut info = crate::limited::BoosterSetInfo {
            code: set_code.to_string(),
            name: set_code.to_string(),
            ..Default::default()
        };
        if let Ok(Some(row)) = sqlx::query(
            "SELECT code, name, has_boosters, num_common, num_uncommon, num_rare, num_land, ratio_mythic, has_basic_lands
             FROM booster_sets WHERE lower(code) = lower(?)",
        )
        .bind(set_code)
        .fetch_optional(&self.pool)
        .await
        {
            info = crate::limited::BoosterSetInfo {
                code: row.get(0),
                name: row.get(1),
                has_boosters: row.get::<i64, _>(2) != 0,
                num_common: row.get::<i64, _>(3).max(0) as usize,
                num_uncommon: row.get::<i64, _>(4).max(0) as usize,
                num_rare: row.get::<i64, _>(5).max(0) as usize,
                num_land: row.get::<i64, _>(6).max(0) as usize,
                ratio_mythic: row.get::<f64, _>(7),
                has_basic_lands: row.get::<i64, _>(8) != 0,
            };
        }
        let rows = sqlx::query(
            "SELECT name, set_code, card_number, rarity, mana_value, colors, COALESCE(types, '')
             FROM cards WHERE lower(set_code) = lower(?)",
        )
        .bind(set_code)
        .fetch_all(&self.pool)
        .await?;
        let cards = rows
            .into_iter()
            .map(|r| {
                let types: String = r.get(6);
                let types_lower = types.to_ascii_lowercase();
                crate::limited::LimitedCard {
                    id: String::new(),
                    name: r.get(0),
                    set_code: r.get(1),
                    card_number: r.get(2),
                    rarity: r.get(3),
                    mana_value: r.get::<i64, _>(4) as i32,
                    colors: r.get::<i64, _>(5) as u8,
                    is_land: types_lower.contains("land"),
                    is_creature: types_lower.contains("creature"),
                }
            })
            .collect();
        Ok((info, cards))
    }

    /// Loads the card list for a registered DraftCube from `catalog.sqlite` v5.
    pub async fn cube_pool(&self, cube_name: &str) -> anyhow::Result<Vec<crate::limited::LimitedCard>> {
        let json: Option<String> = sqlx::query_scalar("SELECT cards_json FROM cubes WHERE lower(name) = lower(?)")
            .bind(cube_name)
            .fetch_optional(&self.pool)
            .await
            .ok()
            .flatten();
        let Some(json) = json else { return Ok(Vec::new()) };
        let names: Vec<String> = serde_json::from_str(&json).unwrap_or_default();
        let mut out = Vec::with_capacity(names.len());
        for name in names {
            if let Ok(Some(r)) = sqlx::query(
                "SELECT name, set_code, card_number, rarity, mana_value, colors, COALESCE(types, '')
                 FROM cards WHERE lower(name) = lower(?) LIMIT 1",
            )
            .bind(&name)
            .fetch_optional(&self.pool)
            .await
            {
                let types: String = r.get(6);
                let types_lower = types.to_ascii_lowercase();
                out.push(crate::limited::LimitedCard {
                    id: String::new(),
                    name: r.get(0),
                    set_code: r.get(1),
                    card_number: r.get(2),
                    rarity: r.get(3),
                    mana_value: r.get::<i64, _>(4) as i32,
                    colors: r.get::<i64, _>(5) as u8,
                    is_land: types_lower.contains("land"),
                    is_creature: types_lower.contains("creature"),
                });
            }
        }
        Ok(out)
    }

    /// `CardSearchService.lookup`: a view per entry, in order, null for unknown cards; at most 500. The lookups
    /// `findEntry` makes one by one are made here in a few queries for the whole list.
    pub async fn lookup(&self, entries: &[Option<Entry>]) -> anyhow::Result<Vec<Value>> {
        let entries = &entries[..entries.len().min(MAX_LOOKUP)];
        let field = |text: &Option<String>| text.as_deref().unwrap_or("").to_string();

        // 1. by set and number
        let mut keys: Vec<(String, String)> = entries
            .iter()
            .flatten()
            .map(|e| (lower(&field(&e.set_code)), lower(&field(&e.number))))
            .filter(|(set, number)| !set.is_empty() && !number.is_empty())
            .collect();
        keys.sort();
        keys.dedup();
        let exact = self.exact(&keys).await?;

        // 2. by name, for the entries that didn't match a printing
        let wants_name = |e: &Entry| {
            let key = (lower(&field(&e.set_code)), lower(&field(&e.number)));
            !exact.contains_key(&key) && !field(&e.name).is_empty()
        };
        // most entries name a card without a set: the printing Java's findPreferredCoreExpansionCard picks for
        // the name is exported (kind 2), so they need no list of printings
        let names_of = |preferred: bool| {
            let mut queries: Vec<String> = entries
                .iter()
                .flatten()
                .filter(|e| wants_name(e) && field(&e.set_code).is_empty() == preferred)
                .map(|e| lower(&field(&e.name)))
                .collect();
            queries.sort();
            queries.dedup();
            queries
        };
        let without_set = names_of(true);
        let preferred = self.names(&without_set, 2).await?;
        let with_set = names_of(false);
        let by_name = self.names(&with_set, 0).await?;
        // an unknown "A // B": the printings named A
        let mut halves: Vec<String> = with_set
            .iter()
            .filter(|q| !by_name.contains_key(*q))
            .chain(without_set.iter().filter(|q| !preferred.contains_key(*q)))
            .filter(|q| q.contains(" // "))
            .map(|q| q.split(" // ").next().unwrap_or("").to_string())
            .collect();
        halves.sort();
        halves.dedup();
        let by_first_half = self.names(&halves, 1).await?;

        let no_cards = Vec::new();
        let found: Vec<Option<i64>> = entries
            .iter()
            .map(|entry| {
                let entry = entry.as_ref()?;
                let key = (lower(&field(&entry.set_code)), lower(&field(&entry.number)));
                if let Some(id) = exact.get(&key) {
                    return Some(*id);
                }
                let name = lower(&field(&entry.name));
                if name.is_empty() {
                    return None;
                }
                if field(&entry.set_code).is_empty() {
                    if let Some(found) = preferred.get(&name) {
                        return found.first().map(|(id, _)| *id);
                    }
                    if !name.contains(" // ") {
                        return None;
                    }
                    // an unknown "A // B" without a set: the list of A's printings, below
                }
                let cards = by_name.get(&name).unwrap_or_else(|| {
                    if name.contains(" // ") {
                        by_first_half.get(name.split(" // ").next().unwrap_or("")).unwrap_or(&no_cards)
                    } else {
                        &no_cards
                    }
                });
                self.preferred_or_latest(cards, &field(&entry.set_code))
            })
            .collect();

        let mut ids: Vec<i64> = found.iter().flatten().copied().collect();
        ids.sort_unstable();
        ids.dedup();
        let views = self.views(&ids).await?;
        // each card gets ids of its own, as Java's views do
        found
            .iter()
            .map(|id| match id {
                None => Ok(Value::Null),
                Some(id) => views.get(id).map(fresh_ids).ok_or_else(|| anyhow::anyhow!("printing {id} has no view")),
            })
            .collect()
    }

    /// `CardSearchService.search`: returns views or a domain validation error message.
    pub async fn search(
        &self,
        criteria: &Value,
        filters: Option<&Value>,
    ) -> anyhow::Result<Result<Vec<Value>, String>> {
        let ids = match self.cards.search(criteria, filters) {
            crate::search::Found::Printings(ids) => ids,
            crate::search::Found::Error(why) => {
                return Ok(Err(why.to_string()));
            }
        };
        let mut unique = ids.clone();
        unique.sort_unstable();
        unique.dedup();
        let views = self.views(&unique).await?;
        let out: Vec<Value> = ids
            .iter()
            .map(|id| views.get(id).map(fresh_ids).ok_or_else(|| anyhow::anyhow!("printing {id} has no view")))
            .collect::<anyhow::Result<Vec<_>>>()?;
        Ok(Ok(out))
    }

    /// `DeckValidationService.validate`: validates decks natively across Constructed, Simple, and Commander variants,
    /// returning explicit domain error messages for unknown formats or unknown cards instead of declining.
    pub async fn validate(&self, deck_type: &str, deck: &Value) -> anyhow::Result<Result<Value, String>> {
        use crate::validate::{deck_lists, Card};
        let deck_type = match deck_type {
            "Constructed - Commander" => "Variant Magic - Commander",
            "Constructed - Brawl" => "Variant Magic - Brawl",
            other => other,
        };
        let Some(format) = self.formats.get(deck_type) else {
            return Ok(Err(format!("Unknown deck type: {deck_type}")));
        };
        let Some((main, side)) = deck_lists(deck) else {
            return Ok(Err("Invalid deck payload".into()));
        };
        // `Deck.load`: each copy, the printing a set and number name, else the one preferred for the name
        let mut total = 0usize;
        let mut wanted: Vec<(bool, i64, Option<usize>, String)> = Vec::new();
        let mut keys: Vec<(String, String)> = Vec::new();
        let mut names: Vec<String> = Vec::new();
        for (sideboard, list) in [(false, &main), (true, &side)] {
            'entries: for entry in list.iter() {
                for _ in 0..entry.amount.max(0) {
                    if total > crate::validate::MAX_CARDS_PER_DECK {
                        break 'entries;
                    }
                    let set = entry.set_code.as_deref().unwrap_or("");
                    let number = entry.number.as_deref().unwrap_or("");
                    if !set.is_empty() && !number.is_empty() {
                        let fallback_idx = entry
                            .name
                            .as_deref()
                            .map(str::trim)
                            .filter(|n| !n.is_empty())
                            .map(|n| {
                                names.push(lower(n));
                                names.len() - 1
                            });
                        let label = entry
                            .name
                            .as_deref()
                            .filter(|n| !n.trim().is_empty())
                            .map(|n| format!("{n} [{set}:{number}]"))
                            .unwrap_or_else(|| format!("[{set}:{number}]"));
                        keys.push((lower(set), lower(number)));
                        wanted.push((sideboard, -(keys.len() as i64), fallback_idx, label));
                    } else {
                        let Some(name) = entry.name.as_deref().filter(|n| !n.trim().is_empty()) else {
                            return Ok(Err("Deck contains a card without a name".into()));
                        };
                        names.push(lower(name));
                        wanted.push((sideboard, names.len() as i64, None, name.to_string()));
                    }
                    total += 1;
                }
            }
        }
        let mut unique_keys = keys.clone();
        unique_keys.sort();
        unique_keys.dedup();
        let exact = self.exact(&unique_keys).await?;
        let mut unique_names = names.clone();
        unique_names.sort();
        unique_names.dedup();
        let preferred = self.names(&unique_names, 2).await?;
        let mut ids = Vec::with_capacity(wanted.len());
        for (sideboard, at, fallback_idx, label) in &wanted {
            let id = if *at < 0 {
                exact.get(&keys[(-at - 1) as usize]).copied().or_else(|| {
                    fallback_idx.and_then(|fi| preferred.get(&names[fi]).and_then(|found| found.first()).map(|(id, _)| *id))
                })
            } else {
                preferred.get(&names[(*at - 1) as usize]).and_then(|found| found.first()).map(|(id, _)| *id)
            };
            let Some(id) = id else {
                return Ok(Err(format!("Could not find card: '{label}'")));
            };
            ids.push((*sideboard, id));
        }
        let mut unique: Vec<i64> = ids.iter().map(|(_, id)| *id).collect();
        unique.sort_unstable();
        unique.dedup();
        let mut card_meta: HashMap<i64, (i32, String, String, String)> = HashMap::new();
        for chunk in unique.chunks(500) {
            let sql = format!(
                "SELECT printing, mana_value, types, subtypes, search_rules FROM cards WHERE printing IN ({})",
                vec!["?"; chunk.len()].join(", ")
            );
            let mut query = sqlx::query(&sql);
            for id in chunk {
                query = query.bind(id);
            }
            for row in query.fetch_all(&self.pool).await? {
                card_meta.entry(row.get(0)).or_insert_with(|| {
                    (
                        row.get::<i64, _>(1) as i32,
                        row.get::<Option<String>, _>(2).unwrap_or_default(),
                        row.get::<Option<String>, _>(3).unwrap_or_default(),
                        row.get::<Option<String>, _>(4).unwrap_or_default(),
                    )
                });
            }
        }
        let mut info: HashMap<i64, Card> = HashMap::new();
        for chunk in unique.chunks(500) {
            let cols = if self.has_commander_cols {
                "id, name, set_code, rarity, extra_deck, mass_land_destruction, extra_turn, identity, commander_flags"
            } else {
                "id, name, set_code, rarity, extra_deck, mass_land_destruction, extra_turn, 0, 0"
            };
            let sql = format!("SELECT {cols} FROM printings WHERE id IN ({})", vec!["?"; chunk.len()].join(", "));
            let mut query = sqlx::query(&sql);
            for id in chunk {
                query = query.bind(id);
            }
            for row in query.fetch_all(&self.pool).await? {
                let id: i64 = row.get(0);
                let (mana_value, types, subtypes, search_rules) =
                    card_meta.get(&id).cloned().unwrap_or((0, String::new(), String::new(), String::new()));
                let changeling = search_rules.split('@').any(is_changeling_rule);
                let has_activated_ability =
                    has_basic_land_subtype(&subtypes) || rules_have_activated_ability(search_rules.split('@'));
                info.insert(
                    id,
                    Card {
                        name: row.get(1),
                        set_code: row.get(2),
                        rarity: row.get(3),
                        extra_deck: row.get::<i64, _>(4) != 0,
                        mass_land_destruction: row.get::<i64, _>(5) != 0,
                        extra_turn: row.get::<i64, _>(6) != 0,
                        identity: row.get::<i64, _>(7) as u8,
                        commander_flags: row.get::<i64, _>(8) as u32,
                        mana_value,
                        types,
                        subtypes,
                        changeling,
                        mana_cost_symbols: Vec::new(),
                        has_activated_ability,
                    },
                );
            }
        }
        // Only inflate CardView payloads when a sideboard companion needs front-face mana symbols / rules
        let has_companion = ids.iter().filter(|(side, _)| *side).any(|(_, id)| {
            info.get(id).is_some_and(|c| c.commander_flags & crate::validate::cmd_flags::COMPANION != 0)
        });
        if has_companion {
            if let Ok(views) = self.views(&unique).await {
                for (id, card) in &mut info {
                    if let Some(view) = views.get(id) {
                        enrich_card_from_view(card, view);
                    }
                }
            }
        }
        let (mut cards, mut sideboard) = (Vec::new(), Vec::new());
        for (side, id) in &ids {
            let card = info.get(id).ok_or_else(|| anyhow::anyhow!("printing {id} is missing"))?.clone();
            if *side {
                sideboard.push(card)
            } else {
                cards.push(card)
            }
        }
        // `CardRepository.findCards(name)` for the cards whose rarity or set the format checks
        let mut printings_of: HashMap<String, Vec<(String, String)>> = HashMap::new();
        let mut card_names: Vec<String> = cards
            .iter()
            .chain(&sideboard)
            .filter(|c| crate::validate::Formats::needs_printings(format, c))
            .map(|c| c.name.clone())
            .collect();
        card_names.sort();
        card_names.dedup();
        for chunk in card_names.chunks(400) {
            let sql = format!(
                "SELECT n.query, p.set_code, p.rarity FROM names n JOIN printings p ON p.id = n.printing \
                 WHERE n.kind = 0 AND n.query IN ({}) ORDER BY n.query, n.position",
                vec!["?"; chunk.len()].join(", ")
            );
            let mut query = sqlx::query(&sql);
            for name in chunk {
                query = query.bind(lower(name));
            }
            let by_query: HashMap<String, &String> = chunk.iter().map(|n| (lower(n), n)).collect();
            for row in query.fetch_all(&self.pool).await? {
                let q: String = row.get(0);
                if let Some(name) = by_query.get(&q) {
                    printings_of.entry((*name).clone()).or_default().push((row.get(1), row.get(2)));
                }
            }
        }
        let mut result = match self.formats.validate(deck_type, format, &cards, &sideboard, &printings_of) {
            Some(v) => v,
            None => return Ok(Err(format!("Unsupported deck format: {deck_type}"))),
        };
        if let Some(engine) = self.engine_cards.read().unwrap().clone() {
            let engine_lower: HashSet<String> = engine.iter().map(|n| n.to_lowercase()).collect();
            let mut missing = Vec::new();
            let mut seen = HashSet::new();
            for card in cards.iter().chain(&sideboard) {
                let in_engine = engine.contains(&card.name)
                    || engine_lower.contains(&card.name.to_lowercase())
                    || card.name.split_once(" // ").is_some_and(|(front, _)| {
                        engine.contains(front) || engine_lower.contains(&front.to_lowercase())
                    });
                if !in_engine && seen.insert(card.name.clone()) {
                    missing.push(card.name.clone());
                }
            }
            if !missing.is_empty() {
                missing.sort_by(|a, b| crate::validate::java_cmp(a, b));
                if let Some(obj) = result.as_object_mut() {
                    obj.insert("valid".into(), Value::Bool(false));
                    obj.insert("partlyValid".into(), Value::Bool(false));
                    let errs = obj.entry("errors").or_insert_with(|| Value::Array(Vec::new()));
                    if let Some(arr) = errs.as_array_mut() {
                        for name in missing {
                            arr.push(serde_json::json!({
                                "type": "OTHER",
                                "group": name,
                                "message": "Not yet implemented in Playmat",
                                "cardName": name,
                            }));
                        }
                    }
                }
            }
        }
        Ok(Ok(result))
    }

    /// `CardRepository.findCard(set, number)` for the Career: the printing's name, set, number, rarity (the
    /// `Rarity` name) and whether it has the basic supertype
    pub async fn printing(
        &self,
        set: &str,
        number: &str,
    ) -> anyhow::Result<Option<(String, String, String, String, bool)>> {
        let row = sqlx::query(
            "SELECT p.name, p.set_code, p.card_number, p.rarity, \
             (SELECT c.supertypes FROM cards c WHERE c.printing = p.id ORDER BY c.ord LIMIT 1) \
             FROM exact e JOIN printings p ON p.id = e.printing WHERE e.set_code = ? AND e.card_number = ?",
        )
        .bind(lower(set))
        .bind(lower(number))
        .fetch_optional(&self.pool)
        .await?;
        Ok(row.map(|row| {
            let supertypes: Option<String> = row.get(4);
            (row.get(0), row.get(1), row.get(2), row.get(3), supertypes.is_some_and(|s| s.contains("BASIC")))
        }))
    }

    pub fn card_rows(&self) -> usize {
        self.cards.row_count()
    }

    /// `CardRepository.findCard(set, number)` for each key
    async fn exact(&self, keys: &[(String, String)]) -> anyhow::Result<HashMap<(String, String), i64>> {
        let mut out = HashMap::new();
        for chunk in keys.chunks(400) {
            let sql = format!(
                "SELECT set_code, card_number, printing FROM exact WHERE (set_code, card_number) IN (VALUES {})",
                vec!["(?, ?)"; chunk.len()].join(", ")
            );
            let mut query = sqlx::query(&sql);
            for (set, number) in chunk {
                query = query.bind(set).bind(number);
            }
            for row in query.fetch_all(&self.pool).await? {
                out.insert((row.get(0), row.get(1)), row.get(2));
            }
        }
        Ok(out)
    }

    /// the printings each query finds, in the export's order (kind 0: `findCards(query)`; kind 1: named exactly that)
    async fn names(&self, queries: &[String], kind: i64) -> anyhow::Result<HashMap<String, Vec<(i64, String)>>> {
        let mut out: HashMap<String, Vec<(i64, String)>> = HashMap::new();
        for chunk in queries.chunks(500) {
            let sql = format!(
                "SELECT n.query, n.printing, p.set_code FROM names n JOIN printings p ON p.id = n.printing \
                 WHERE n.kind = ? AND n.query IN ({}) ORDER BY n.query, n.position",
                vec!["?"; chunk.len()].join(", ")
            );
            let mut query = sqlx::query(&sql).bind(kind);
            for name in chunk {
                query = query.bind(name);
            }
            for row in query.fetch_all(&self.pool).await? {
                out.entry(row.get(0)).or_default().push((row.get(1), row.get(2)));
            }
        }
        Ok(out)
    }

    /// `CardRepository.findPreferredOrLatestCard`: the preferred set's printing, else the newest standard-legal
    /// set's, else the newest
    fn preferred_or_latest(&self, cards: &[(i64, String)], preferred_set: &str) -> Option<i64> {
        let mut last_release: Option<i64> = None;
        let mut last_expansion: Option<i64> = None;
        let mut use_card = None;
        for (id, set_code) in cards {
            let Some(set) = self.sets.get(&lower(set_code)) else { continue };
            if preferred_set == set.code {
                return Some(*id);
            }
            if set.standard_legal && last_expansion.is_none_or(|date| set.release_date > date) {
                use_card = Some(*id);
                last_expansion = Some(set.release_date);
            }
            if last_expansion.is_none() && last_release.is_none_or(|date| set.release_date > date) {
                use_card = Some(*id);
                last_release = Some(set.release_date);
            }
        }
        use_card
    }

    async fn views(&self, ids: &[i64]) -> anyhow::Result<HashMap<i64, Value>> {
        let mut out = HashMap::new();
        for chunk in ids.chunks(500) {
            let sql = format!("SELECT id, view FROM printings WHERE id IN ({})", vec!["?"; chunk.len()].join(", "));
            let mut query = sqlx::query(&sql);
            for id in chunk {
                query = query.bind(id);
            }
            for row in query.fetch_all(&self.pool).await? {
                let compressed: Vec<u8> = row.get(1);
                out.insert(row.get(0), serde_json::from_slice(&inflate(&compressed, &self.dictionary)?)?);
            }
        }
        Ok(out)
    }
}

/// raw deflate with a preset dictionary (`CatalogExport.Printings.compress`)
fn inflate(compressed: &[u8], dictionary: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut inflater = Decompress::new(false);
    if !dictionary.is_empty() {
        inflater.set_dictionary(dictionary)?;
    }
    let mut out = Vec::with_capacity(compressed.len() * 12);
    loop {
        out.reserve(16 * 1024);
        let (read, written) = (inflater.total_in(), inflater.total_out());
        let status = inflater.decompress_vec(&compressed[read as usize..], &mut out, FlushDecompress::Finish)?;
        if status == Status::StreamEnd {
            return Ok(out);
        }
        if inflater.total_in() == read && inflater.total_out() == written {
            anyhow::bail!("card view cut short");
        }
    }
}

/// the view with every UUID replaced by a new one (the same new one wherever the same id appears)
fn fresh_ids(view: &Value) -> Value {
    fn walk(value: &Value, ids: &mut HashMap<String, String>) -> Value {
        match value {
            Value::String(text) if playmat_protocol::compare::is_uuid(text) => {
                Value::String(ids.entry(text.clone()).or_insert_with(|| uuid::Uuid::new_v4().to_string()).clone())
            }
            Value::Array(items) => Value::Array(items.iter().map(|item| walk(item, ids)).collect()),
            Value::Object(fields) => {
                Value::Object(fields.iter().map(|(key, value)| (key.clone(), walk(value, ids))).collect())
            }
            other => other.clone(),
        }
    }
    walk(view, &mut HashMap::new())
}

fn enrich_card_from_view(card: &mut crate::validate::Card, view: &Value) {
    if card.subtypes.is_empty() {
        if let Some(arr) = view.get("subTypes").and_then(Value::as_array) {
            let joined: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
            if !joined.is_empty() {
                card.subtypes = joined.join(",");
            }
        }
    }
    let mut symbols: Vec<String> = view
        .get("manaCostLeftStr")
        .and_then(Value::as_array)
        .map(|arr| arr.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    if view.get("isSplitCard").and_then(Value::as_bool).unwrap_or(false) {
        if let Some(arr) = view.get("manaCostRightStr").and_then(Value::as_array) {
            symbols.extend(arr.iter().filter_map(Value::as_str).map(str::to_string));
        }
    }
    card.mana_cost_symbols = symbols;
    if let Some(arr) = view.get("rules").and_then(Value::as_array) {
        let rules: Vec<&str> = arr.iter().filter_map(Value::as_str).collect();
        card.changeling = rules.iter().copied().any(is_changeling_rule);
        card.has_activated_ability =
            has_basic_land_subtype(&card.subtypes) || rules_have_activated_ability(rules.into_iter());
    } else if has_basic_land_subtype(&card.subtypes) {
        card.has_activated_ability = true;
    }
}

fn strip_html_tags(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut in_tag = false;
    for ch in text.chars() {
        match ch {
            '<' => in_tag = true,
            '>' if in_tag => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn strip_parens_and_quotes(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut paren_depth: u32 = 0;
    let mut in_quote = false;
    for ch in text.chars() {
        if ch == '"' {
            in_quote = !in_quote;
            continue;
        }
        if in_quote {
            continue;
        }
        match ch {
            '(' => paren_depth = paren_depth.saturating_add(1),
            ')' => paren_depth = paren_depth.saturating_sub(1),
            _ if paren_depth == 0 => out.push(ch),
            _ => {}
        }
    }
    out
}

fn has_basic_land_subtype(subtypes: &str) -> bool {
    subtypes.split([',', ' ']).any(|s| {
        matches!(s.trim().to_ascii_uppercase().as_str(), "PLAINS" | "ISLAND" | "SWAMP" | "MOUNTAIN" | "FOREST")
    })
}

fn starts_with_keyword(seg: &str, keyword: &str) -> bool {
    seg.strip_prefix(keyword).is_some_and(|rest| rest.is_empty() || !rest.as_bytes()[0].is_ascii_alphabetic())
}

fn is_changeling_rule(rule: &str) -> bool {
    let clean = strip_parens_and_quotes(&strip_html_tags(rule)).to_ascii_lowercase();
    let trimmed = clean.trim();
    trimmed.contains("is every creature type")
        || trimmed.split(',').any(|seg| starts_with_keyword(seg.trim(), "changeling"))
}

fn is_activated_keyword_line(clean_lower: &str) -> bool {
    const KEYWORDS: [&str; 22] = [
        "equip",
        "reconfigure",
        "crew",
        "saddle",
        "station",
        "fortify",
        "level up",
        "craft",
        "unearth",
        "ninjutsu",
        "commander ninjutsu",
        "embalm",
        "eternalize",
        "encore",
        "scavenge",
        "outlast",
        "transfigure",
        "transmute",
        "reinforce",
        "aura swap",
        "meditate",
        "power up",
    ];
    for seg in clean_lower.split(',') {
        let seg = seg.trim();
        if seg.is_empty() {
            continue;
        }
        if KEYWORDS.iter().any(|kw| starts_with_keyword(seg, kw)) {
            return true;
        }
        let mut words = seg.split(|c: char| !c.is_ascii_alphabetic()).filter(|w| !w.is_empty());
        if let Some(first) = words.next() {
            if first.ends_with("cycling") {
                return true;
            }
            if first == "basic" && words.next() == Some("landcycling") {
                return true;
            }
        }
    }
    false
}

fn rule_is_activated_ability(rule: &str) -> bool {
    let clean = strip_parens_and_quotes(&strip_html_tags(rule));
    let trimmed = clean.trim();
    if trimmed.is_empty() {
        return false;
    }
    if let Some((before, after)) = trimmed.split_once(':') {
        let before = before.trim();
        let after = after.trim();
        if !before.is_empty() && !after.is_empty() {
            let bl = before.to_ascii_lowercase();
            if !bl.starts_with("choose ") && bl != "note" && bl != "hint" {
                return true;
            }
        }
    }
    is_activated_keyword_line(&trimmed.to_ascii_lowercase())
}

fn rules_have_activated_ability<'a>(mut rules: impl Iterator<Item = &'a str>) -> bool {
    rules.any(rule_is_activated_ability)
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Compress, Compression, FlushCompress};

    #[test]
    fn inflates_with_the_dictionary() {
        let dictionary = br#"{"name":"Lightning Bolt","rules":["deals 3 damage"]}"#;
        let view = br#"{"name":"Lightning Strike","rules":["deals 3 damage to any target"]}"#;
        let mut deflater = Compress::new(Compression::best(), false);
        deflater.set_dictionary(dictionary).unwrap();
        let mut compressed = Vec::with_capacity(256);
        deflater.compress_vec(view, &mut compressed, FlushCompress::Finish).unwrap();
        assert_eq!(inflate(&compressed, dictionary).unwrap(), view);
    }

    #[test]
    fn new_ids_keep_their_pairs() {
        let id = "0b6f2c1e-3d4a-4e5f-8a9b-1c2d3e4f5a6b";
        let view = serde_json::json!({"cardId": id, "second": {"cardId": id, "parentId": "x"}, "name": "Shock"});
        let fresh = fresh_ids(&view);
        assert_ne!(fresh["cardId"], view["cardId"]);
        assert_eq!(fresh["cardId"], fresh["second"]["cardId"]);
        assert_eq!(fresh["second"]["parentId"], "x");
        assert_eq!(fresh["name"], "Shock");
    }

    #[test]
    fn companion_metadata_extraction_handles_activated_abilities_mana_costs_and_changeling() {
        let base_card = |name: &str, subtypes: &str| crate::validate::Card {
            name: name.into(),
            set_code: "IKO".into(),
            rarity: "RARE".into(),
            extra_deck: false,
            mass_land_destruction: false,
            extra_turn: false,
            identity: 0,
            commander_flags: 0,
            mana_value: 2,
            types: "CREATURE".into(),
            subtypes: subtypes.into(),
            changeling: false,
            mana_cost_symbols: Vec::new(),
            has_activated_ability: false,
        };

        // Basic land subtype implies mana activated ability even when rules are empty
        let mut mountain = base_card("Mountain", "Mountain");
        enrich_card_from_view(&mut mountain, &serde_json::json!({"rules": [], "manaCostLeftStr": []}));
        assert!(mountain.has_activated_ability);

        // Explicit activated ability, loyalty ability, and keyword activated abilities
        for rule in [
            "{T}: Add {C}.",
            "+1: Draw a card.",
            "Cycling {2} ({2}, Discard this card: Draw a card.)",
            "Basic landcycling {2}",
            "Equip {2}",
            "Crew 3",
            "Saddle 2",
            "Unearth {2}{B}",
            "Commander ninjutsu {U}{B}",
            "<i>Channel</i> &mdash; {1}{G}, Discard this card: Draw a card.",
        ] {
            assert!(rule_is_activated_ability(rule), "expected activated ability for: {rule}");
        }

        // Non-activated rules, quoted granted abilities, and special actions
        for rule in [
            "Flying",
            "Morph {3} (You may cast this card face down as a 2/2 creature for {3}.)",
            "Equipped creature gets +2/+2 and has \"{T}: Draw a card.\"",
            "Enchanted creature has \"{1}: Regenerate this creature.\"",
            "Ward {2}",
            "Choose one:",
        ] {
            assert!(!rule_is_activated_ability(rule), "did not expect activated ability for: {rule}");
        }

        // Split card combines both halves' mana symbols; Adventure keeps only left (main) cost
        let mut split = base_card("Fire // Ice", "");
        enrich_card_from_view(
            &mut split,
            &serde_json::json!({
                "isSplitCard": true,
                "manaCostLeftStr": ["{1}", "{R}"],
                "manaCostRightStr": ["{1}", "{U}"],
                "rules": []
            }),
        );
        assert_eq!(split.mana_cost_symbols, vec!["{1}", "{R}", "{1}", "{U}"]);

        let mut adv = base_card("Bonecrusher Giant", "Giant");
        enrich_card_from_view(
            &mut adv,
            &serde_json::json!({
                "isSplitCard": false,
                "manaCostLeftStr": ["{2}", "{R}"],
                "manaCostRightStr": ["{1}", "{R}"],
                "rules": ["Whenever Bonecrusher Giant becomes the target of a spell, it deals 2 damage to that spell's controller."]
            }),
        );
        assert_eq!(adv.mana_cost_symbols, vec!["{2}", "{R}"]);
        assert!(!adv.has_activated_ability);

        // Changeling detection + DFC front-face override
        let mut dfc = base_card("Delver of Secrets", "Human,Wizard");
        dfc.has_activated_ability = true; // simulated back-face search_rules hit
        enrich_card_from_view(
            &mut dfc,
            &serde_json::json!({
                "manaCostLeftStr": ["{U}"],
                "rules": ["At the beginning of your upkeep, look at the top card of your library."]
            }),
        );
        assert!(!dfc.has_activated_ability);

        let mut automaton = base_card("Universal Automaton", "");
        enrich_card_from_view(
            &mut automaton,
            &serde_json::json!({
                "subTypes": ["Shapeshifter"],
                "manaCostLeftStr": ["{1}"],
                "rules": ["Changeling (This card is every creature type.)"]
            }),
        );
        assert!(automaton.changeling);
        assert_eq!(automaton.subtypes, "Shapeshifter");
        assert!(!is_changeling_rule("Target creature gains changeling until end of turn."));
    }
}
