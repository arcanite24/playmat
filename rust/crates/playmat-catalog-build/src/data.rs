//! Loads declarative format, bracket, booster-set, and draft-cube data from `data/`.

use anyhow::{Context, Result};
use serde::Deserialize;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone, Deserialize)]
#[allow(dead_code)]
pub struct BoosterSetDef {
    pub code: String,
    pub name: String,
    pub release_date: String,
    pub set_type: String,
    #[serde(default)]
    pub block_name: String,
    #[serde(default)]
    pub rotation_set: bool,
    #[serde(default)]
    pub has_boosters: bool,
    #[serde(default = "default_true")]
    pub has_basic_lands: bool,
    #[serde(default)]
    pub num_common: i64,
    #[serde(default)]
    pub num_uncommon: i64,
    #[serde(default)]
    pub num_rare: i64,
    #[serde(default)]
    pub num_land: i64,
    #[serde(default)]
    pub ratio_mythic: f64,
    #[serde(default)]
    pub max_card_number_in_booster: i64,
}

fn default_true() -> bool {
    true
}

impl BoosterSetDef {
    pub fn is_standard_legal(&self) -> bool {
        matches!(self.set_type.as_str(), "CORE" | "EXPANSION" | "SUPPLEMENTAL_STANDARD_LEGAL")
    }

    pub fn is_modern_legal(&self) -> bool {
        self.is_standard_legal() || self.set_type == "SUPPLEMENTAL_MODERN_LEGAL"
    }

    pub fn is_historic_legal(&self) -> bool {
        self.is_standard_legal() || self.set_type == "MAGIC_ARENA"
    }

    pub fn is_eternal_legal(&self) -> bool {
        !matches!(self.set_type.as_str(), "CUSTOM_SET" | "JOKE_SET" | "REMIX" | "MAGIC_ARENA")
    }

    pub fn release_date_millis(&self) -> i64 {
        iso_date_to_epoch_millis(&self.release_date).unwrap_or(0)
    }
}

#[derive(Debug, Deserialize)]
struct BoostersFile {
    #[serde(default)]
    sets: Vec<BoosterSetDef>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct BracketsData {
    #[serde(default)]
    pub game_changers: Vec<String>,
    #[serde(default)]
    pub fast_mana_game_changers: Vec<String>,
    #[serde(default)]
    pub combos: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct BaseFormatFile {
    #[serde(default)]
    banned: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
struct RawFormatFile {
    name: String,
    #[serde(default)]
    order: i64,
    #[serde(default)]
    plain: bool,
    #[serde(default)]
    title: String,
    #[serde(default)]
    short_name: String,
    #[serde(default)]
    deck_min: i64,
    #[serde(default)]
    sideboard_min: i64,
    #[serde(default)]
    is_constructed: bool,
    #[serde(default)]
    include_constructed_base_bans: bool,
    #[serde(default = "default_none_rule")]
    set_rule: String,
    #[serde(default)]
    set_since: String,
    #[serde(default)]
    extra_sets: Vec<String>,
    #[serde(default)]
    set_codes: Vec<String>,
    #[serde(default)]
    banned: Vec<String>,
    #[serde(default)]
    restricted: Vec<String>,
    #[serde(default)]
    single: Vec<String>,
    #[serde(default)]
    rarities: Vec<String>,
    #[serde(default)]
    banned_commander: Vec<String>,
    #[serde(default)]
    banned_partner: Vec<String>,
    #[serde(default)]
    banned_companion: Vec<String>,
}

fn default_none_rule() -> String {
    "none".to_string()
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ResolvedFormat {
    pub name: String,
    pub order: i64,
    pub plain: bool,
    pub title: String,
    pub short_name: String,
    pub deck_min: i64,
    pub sideboard_min: i64,
    pub is_constructed: bool,
    pub set_codes: Vec<String>,
    pub banned: Vec<String>,
    pub restricted: Vec<String>,
    pub single: Vec<String>,
    pub rarities: Vec<String>,
    pub banned_commander: Vec<String>,
    pub banned_partner: Vec<String>,
    pub banned_companion: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CubeDef {
    pub name: String,
    #[serde(default)]
    pub order: i64,
    #[serde(default)]
    pub cards: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DeclarativeData {
    pub sets: Vec<BoosterSetDef>,
    pub sets_by_code: BTreeMap<String, BoosterSetDef>,
    pub formats: Vec<ResolvedFormat>,
    pub brackets: BracketsData,
    pub cubes: Vec<CubeDef>,
}

impl DeclarativeData {
    pub fn load(data_dir: &Path, as_of: (i32, u32, u32)) -> Result<Self> {
        let sets = load_boosters(&data_dir.join("boosters"))?;
        let mut sets_by_code = BTreeMap::new();
        for s in &sets {
            sets_by_code.insert(s.code.to_ascii_uppercase(), s.clone());
        }
        let (formats, brackets) = load_formats_and_brackets(&data_dir.join("formats"), &sets, as_of)?;
        let cubes = load_cubes(&data_dir.join("cubes"))?;
        Ok(Self { sets, sets_by_code, formats, brackets, cubes })
    }

    /// Deterministic hex digest of formats, brackets, sets, and cubes for `meta.stamp`.
    pub fn digest(&self) -> String {
        let mut hash: u64 = 0xcbf29ce484222325;
        let mut feed = |s: &str| {
            for b in s.as_bytes() {
                hash ^= *b as u64;
                hash = hash.wrapping_mul(0x100000001b3);
            }
            hash ^= 0xff;
            hash = hash.wrapping_mul(0x100000001b3);
        };
        for f in &self.formats {
            feed(&f.name);
            feed(if f.plain { "1" } else { "0" });
            feed(&f.deck_min.to_string());
            feed(&f.sideboard_min.to_string());
            for code in &f.set_codes {
                feed(code);
            }
            for list in [
                &f.banned,
                &f.restricted,
                &f.single,
                &f.rarities,
                &f.banned_commander,
                &f.banned_partner,
                &f.banned_companion,
            ] {
                for item in list {
                    feed(item);
                }
            }
        }
        for s in &self.brackets.game_changers {
            feed(s);
        }
        for s in &self.brackets.fast_mana_game_changers {
            feed(s);
        }
        for s in &self.brackets.combos {
            feed(s);
        }
        for set in &self.sets {
            feed(&set.code);
            feed(&set.release_date);
            feed(&set.set_type);
        }
        for cube in &self.cubes {
            feed(&cube.name);
            feed(&cube.cards.len().to_string());
        }
        format!("{hash:016x}")
    }
}

fn sorted_files_with_ext(dir: &Path, ext: &str) -> Result<Vec<PathBuf>> {
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    for entry in fs::read_dir(dir).with_context(|| format!("reading directory {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.is_file() && path.extension().and_then(|s| s.to_str()) == Some(ext) {
            files.push(path);
        }
    }
    files.sort();
    Ok(files)
}

fn load_boosters(dir: &Path) -> Result<Vec<BoosterSetDef>> {
    let mut all = Vec::new();
    for path in sorted_files_with_ext(dir, "toml")? {
        let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let value: toml::Value = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        if value.get("sets").is_some() {
            let parsed: BoostersFile = toml::from_str(&text).with_context(|| format!("decoding {}", path.display()))?;
            all.extend(parsed.sets);
        } else if value.get("code").is_some() {
            let single: BoosterSetDef =
                toml::from_str(&text).with_context(|| format!("decoding {}", path.display()))?;
            all.push(single);
        }
    }
    all.sort_by(|a, b| a.code.cmp(&b.code));
    Ok(all)
}

fn load_formats_and_brackets(
    dir: &Path,
    sets: &[BoosterSetDef],
    as_of: (i32, u32, u32),
) -> Result<(Vec<ResolvedFormat>, BracketsData)> {
    let mut base_bans: Vec<String> = Vec::new();
    let mut brackets = BracketsData::default();
    let mut raw_formats: Vec<RawFormatFile> = Vec::new();

    for path in sorted_files_with_ext(dir, "toml")? {
        let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let value: toml::Value = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        let kind = value.get("kind").and_then(|v| v.as_str()).unwrap_or("format");
        match kind {
            "base" => {
                let parsed: BaseFormatFile =
                    toml::from_str(&text).with_context(|| format!("decoding {}", path.display()))?;
                base_bans = parsed.banned;
            }
            "brackets" => {
                brackets = toml::from_str(&text).with_context(|| format!("decoding {}", path.display()))?;
            }
            _ => {
                let parsed: RawFormatFile =
                    toml::from_str(&text).with_context(|| format!("decoding {}", path.display()))?;
                raw_formats.push(parsed);
            }
        }
    }

    raw_formats.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
    let as_of_iso = format!("{:04}-{:02}-{:02}", as_of.0, as_of.1, as_of.2);

    let mut resolved = Vec::with_capacity(raw_formats.len());
    for raw in raw_formats {
        let set_codes = resolve_format_sets(&raw, sets, as_of, &as_of_iso);
        let mut banned = Vec::new();
        if raw.include_constructed_base_bans {
            banned.extend(base_bans.iter().cloned());
        }
        banned.extend(raw.banned);
        resolved.push(ResolvedFormat {
            name: raw.name,
            order: raw.order,
            plain: raw.plain,
            title: raw.title,
            short_name: raw.short_name,
            deck_min: raw.deck_min,
            sideboard_min: raw.sideboard_min,
            is_constructed: raw.is_constructed,
            set_codes,
            banned,
            restricted: raw.restricted,
            single: raw.single,
            rarities: raw.rarities,
            banned_commander: raw.banned_commander,
            banned_partner: raw.banned_partner,
            banned_companion: raw.banned_companion,
        });
    }

    Ok((resolved, brackets))
}

fn resolve_format_sets(
    raw: &RawFormatFile,
    sets: &[BoosterSetDef],
    as_of: (i32, u32, u32),
    as_of_iso: &str,
) -> Vec<String> {
    if !raw.is_constructed {
        return Vec::new();
    }
    let mut codes: Vec<String> = match raw.set_rule.as_str() {
        "standard_rotation" => {
            let mut rot: Vec<&BoosterSetDef> =
                sets.iter().filter(|s| s.rotation_set && s.release_date.as_str() <= as_of_iso).collect();
            rot.sort_by(|a, b| b.release_date.cmp(&a.release_date));
            let earliest = rot.get(2).map(|s| s.release_date.as_str()).unwrap_or("1993-01-01");
            sets.iter()
                .filter(|s| s.is_standard_legal() && s.release_date.as_str() >= earliest)
                .map(|s| s.code.clone())
                .collect()
        }
        "extended" => {
            // Java Calendar.MONTH is 0-indexed: month > 9 means November or December.
            let cutoff_year = if as_of.1 > 10 { as_of.0 - 3 } else { as_of.0 - 4 };
            let cutoff = format!("{cutoff_year:04}-09-01");
            sets.iter().filter(|s| s.is_standard_legal() && s.release_date > cutoff).map(|s| s.code.clone()).collect()
        }
        "standard_since" => sets
            .iter()
            .filter(|s| s.is_standard_legal() && s.release_date >= raw.set_since)
            .map(|s| s.code.clone())
            .collect(),
        "modern_since" => sets
            .iter()
            .filter(|s| s.is_modern_legal() && s.release_date >= raw.set_since)
            .map(|s| s.code.clone())
            .collect(),
        "historic_since" => sets
            .iter()
            .filter(|s| s.is_historic_legal() && s.release_date >= raw.set_since)
            .map(|s| s.code.clone())
            .collect(),
        "eternal" => sets.iter().filter(|s| s.is_eternal_legal()).map(|s| s.code.clone()).collect(),
        "all" => sets.iter().map(|s| s.code.clone()).collect(),
        "explicit" => raw.set_codes.clone(),
        _ => Vec::new(),
    };

    if !raw.extra_sets.is_empty() {
        let mut seen: HashSet<String> = codes.iter().cloned().collect();
        for extra in &raw.extra_sets {
            if seen.insert(extra.clone()) {
                codes.push(extra.clone());
            }
        }
    }
    codes
}

fn load_cubes(dir: &Path) -> Result<Vec<CubeDef>> {
    let mut cubes = Vec::new();
    for path in sorted_files_with_ext(dir, "json")? {
        let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
        let cube: CubeDef = serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
        cubes.push(cube);
    }
    cubes.sort_by(|a, b| a.order.cmp(&b.order).then_with(|| a.name.cmp(&b.name)));
    Ok(cubes)
}

pub fn parse_iso_date(s: &str) -> Result<(i32, u32, u32)> {
    let mut parts = s.trim().split('-');
    let y: i32 = parts.next().context("missing year")?.parse().context("invalid year")?;
    let m: u32 = parts.next().context("missing month")?.parse().context("invalid month")?;
    let d: u32 = parts.next().context("missing day")?.parse().context("invalid day")?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        anyhow::bail!("invalid calendar date: {s}");
    }
    Ok((y, m, d))
}

/// Howard Hinnant's Gregorian calendar days-since-1970-01-01 conversion.
pub fn days_from_civil(year: i32, month: u32, day: u32) -> i64 {
    let y = year as i64 - if month <= 2 { 1 } else { 0 };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = (y - era * 400) as u64;
    let m = month as u64;
    let d = day as u64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe as i64 - 719_468
}

/// Inverse of `days_from_civil`.
pub fn civil_from_days(z: i64) -> (i32, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + if m <= 2 { 1 } else { 0 };
    (year as i32, m as u32, d as u32)
}

pub fn iso_date_to_epoch_millis(s: &str) -> Result<i64> {
    let (y, m, d) = parse_iso_date(s)?;
    Ok(days_from_civil(y, m, d) * 86_400_000)
}

pub fn today_utc_ymd() -> (i32, u32, u32) {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    civil_from_days(secs / 86_400)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date_round_trip() {
        assert_eq!(days_from_civil(1970, 1, 1), 0);
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(days_from_civil(2024, 11, 15)), (2024, 11, 15));
        assert_eq!(iso_date_to_epoch_millis("1970-01-02").unwrap(), 86_400_000);
    }
}
