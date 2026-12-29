//! Pure-Rust Career content loader reading `data/career/` (with fallback to
//! `Mage.Server/src/main/resources/career/`) and optional uploaded `.zip` content packs.
//! Builds all Career mode specs and in-memory `career-views` without requiring Java or
//! `career-views.json`.

use flate2::read::DeflateDecoder;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use tracing::warn;

const BASIC_NAMES: [&str; 12] = [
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

/// Resolves the Career content directory:
/// 1. `XMAGE_PLATFORM_CAREER_CONTENT` env var (when set and existing)
/// 2. `data/career` (walking up from CWD for tests run inside `rust/`)
/// 3. `Mage.Server/src/main/resources/career` (fallback before asset relocation)
pub fn resolve_career_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("XMAGE_PLATFORM_CAREER_CONTENT") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let candidates = ["data/career", "career-content", "Mage.Server/src/main/resources/career"];
    let cwd = std::env::current_dir().ok();
    if let Some(cwd) = cwd.as_deref() {
        for rel in candidates {
            let mut dir = Some(cwd);
            for _ in 0..5 {
                let Some(base) = dir else { break };
                let candidate = base.join(rel);
                if candidate.join("opponents.json").is_file() || candidate.join("levels.json").is_file() {
                    return Some(candidate);
                }
                dir = base.parent();
            }
        }
    }
    let deployed = PathBuf::from("/opt/xmage/career-content");
    if deployed.join("opponents.json").is_file() || deployed.join("levels.json").is_file() {
        return Some(deployed);
    }
    None
}

/// Parses an XMage `.dck` deck file into `DeckCardLists` JSON (`name`, `cards`, `sideboard`).
pub fn parse_dck(text: &str, fallback_name: &str) -> Value {
    let mut name = fallback_name.to_string();
    let mut cards: Vec<Value> = Vec::new();
    let mut sideboard: Vec<Value> = Vec::new();

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() || line.starts_with("//") || line.starts_with('#') || line.starts_with("LAYOUT ") {
            continue;
        }
        if let Some(rest) = line.strip_prefix("NAME:") {
            let trimmed = rest.trim();
            if !trimmed.is_empty() {
                name = trimmed.to_string();
            }
            continue;
        }
        let (is_sb, body) = match line.strip_prefix("SB:") {
            Some(rest) => (true, rest.trim()),
            None => (false, line),
        };
        let Some((count_str, rest)) = body.split_once(char::is_whitespace) else {
            continue;
        };
        let Ok(amount) = count_str.trim().trim_end_matches('x').parse::<i64>() else {
            continue;
        };
        if amount <= 0 {
            continue;
        }
        let rest = rest.trim();
        let (set_code, card_number, card_name) = if let Some(inner) = rest.strip_prefix('[') {
            if let Some((bracket, after)) = inner.split_once(']') {
                let (sc, cn) = bracket.split_once(':').unwrap_or((bracket, ""));
                (sc.trim().to_string(), cn.trim().to_string(), after.trim().to_string())
            } else {
                (String::new(), String::new(), rest.to_string())
            }
        } else {
            (String::new(), String::new(), rest.to_string())
        };
        if card_name.is_empty() {
            continue;
        }
        let mut entry = Map::new();
        entry.insert("cardName".into(), json!(card_name));
        if !set_code.is_empty() {
            entry.insert("setCode".into(), json!(set_code));
        }
        if !card_number.is_empty() {
            entry.insert("cardNumber".into(), json!(card_number));
        }
        entry.insert("amount".into(), json!(amount));
        if is_sb {
            sideboard.push(Value::Object(entry));
        } else {
            cards.push(Value::Object(entry));
        }
    }

    json!({
        "name": name,
        "cards": cards,
        "sideboard": sideboard,
    })
}

/// Parses `jumpstart.txt` themed 20-card packs (`# Theme Name` followed by `<count> <SET> <NUM> <Card Name>`).
pub fn parse_jumpstart(text: &str) -> Vec<(String, Value)> {
    let mut packs = Vec::new();
    let mut current_name: Option<String> = None;
    let mut current_cards: Vec<Value> = Vec::new();

    let flush = |packs: &mut Vec<(String, Value)>, name: &mut Option<String>, cards: &mut Vec<Value>| {
        if let Some(pack_name) = name.take() {
            if !cards.is_empty() {
                let deck = json!({
                    "name": pack_name,
                    "cards": std::mem::take(cards),
                    "sideboard": [],
                });
                packs.push((pack_name, deck));
            }
        }
        cards.clear();
    };

    for raw_line in text.lines() {
        let line = raw_line.trim();
        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('#') {
            flush(&mut packs, &mut current_name, &mut current_cards);
            let title = header.trim();
            if !title.is_empty() {
                current_name = Some(title.to_string());
            }
            continue;
        }
        let mut parts = line.splitn(4, char::is_whitespace);
        let (Some(count_s), Some(set_s), Some(num_s), Some(card_s)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        else {
            continue;
        };
        let Ok(amount) = count_s.parse::<i64>() else {
            continue;
        };
        let card_name = card_s.trim();
        if amount <= 0 || card_name.is_empty() {
            continue;
        }
        current_cards.push(json!({
            "cardName": card_name,
            "setCode": set_s.trim(),
            "cardNumber": num_s.trim(),
            "amount": amount,
        }));
    }
    flush(&mut packs, &mut current_name, &mut current_cards);
    packs
}

/// Minimal safe ZIP archive reader (supports compression methods 0 = store and 8 = deflate).
pub fn load_zip_entries(bytes: &[u8]) -> Result<HashMap<String, Vec<u8>>, String> {
    const EOCD_SIG: [u8; 4] = [0x50, 0x4b, 0x05, 0x06];
    const CD_SIG: [u8; 4] = [0x50, 0x4b, 0x01, 0x02];
    const LFH_SIG: [u8; 4] = [0x50, 0x4b, 0x03, 0x04];
    const MAX_ENTRY_BYTES: u64 = 2 * 1024 * 1024;
    const MAX_ARCHIVE_BYTES: usize = 16 * 1024 * 1024;

    if bytes.len() < 22 {
        return Err("ZIP archive is too short".into());
    }
    let search_start = bytes.len().saturating_sub(65_557);
    let eocd_pos = (search_start..=bytes.len() - 22)
        .rev()
        .find(|&i| bytes[i..i + 4] == EOCD_SIG)
        .ok_or_else(|| "ZIP end-of-central-directory signature not found".to_string())?;

    let read_u16 = |off: usize| -> Result<u16, String> {
        let s = bytes.get(off..off + 2).ok_or_else(|| "truncated ZIP header".to_string())?;
        Ok(u16::from_le_bytes([s[0], s[1]]))
    };
    let read_u32 = |off: usize| -> Result<u32, String> {
        let s = bytes.get(off..off + 4).ok_or_else(|| "truncated ZIP header".to_string())?;
        Ok(u32::from_le_bytes([s[0], s[1], s[2], s[3]]))
    };

    let cd_entries = read_u16(eocd_pos + 10)? as usize;
    let cd_offset = read_u32(eocd_pos + 16)? as usize;
    let mut pos = cd_offset;
    let mut entries = HashMap::new();
    let mut total_bytes: usize = 0;

    for _ in 0..cd_entries {
        if bytes.get(pos..pos + 4) != Some(&CD_SIG) {
            return Err("invalid ZIP central directory entry".into());
        }
        let method = read_u16(pos + 10)?;
        let comp_size = read_u32(pos + 20)? as usize;
        let uncomp_size = read_u32(pos + 24)? as usize;
        let name_len = read_u16(pos + 28)? as usize;
        let extra_len = read_u16(pos + 30)? as usize;
        let comment_len = read_u16(pos + 32)? as usize;
        let local_offset = read_u32(pos + 42)? as usize;

        let name_bytes = bytes.get(pos + 46..pos + 46 + name_len).ok_or_else(|| "truncated entry name".to_string())?;
        let raw_name = String::from_utf8_lossy(name_bytes).replace('\\', "/");
        pos = pos + 46 + name_len + extra_len + comment_len;

        if raw_name.ends_with('/') || raw_name.contains("..") {
            continue;
        }
        if uncomp_size as u64 > MAX_ENTRY_BYTES {
            return Err(format!("ZIP entry {raw_name} exceeds 2 MB decompressed limit"));
        }
        if bytes.get(local_offset..local_offset + 4) != Some(&LFH_SIG) {
            return Err(format!("invalid local header for {raw_name}"));
        }
        let lfh_name_len = read_u16(local_offset + 26)? as usize;
        let lfh_extra_len = read_u16(local_offset + 28)? as usize;
        let data_start = local_offset + 30 + lfh_name_len + lfh_extra_len;
        let data_end = data_start.checked_add(comp_size).ok_or_else(|| "ZIP entry size overflow".to_string())?;
        let comp = bytes.get(data_start..data_end).ok_or_else(|| format!("truncated data for {raw_name}"))?;

        let decoded = match method {
            0 => {
                if comp.len() as u64 > MAX_ENTRY_BYTES {
                    return Err(format!("ZIP entry {raw_name} exceeds 2 MB limit"));
                }
                comp.to_vec()
            }
            8 => {
                let mut dec = DeflateDecoder::new(comp).take(MAX_ENTRY_BYTES + 1);
                let mut out = Vec::with_capacity(uncomp_size.min(1024 * 1024));
                dec.read_to_end(&mut out).map_err(|e| format!("deflate error in {raw_name}: {e}"))?;
                if out.len() as u64 > MAX_ENTRY_BYTES {
                    return Err(format!("ZIP entry {raw_name} exceeds 2 MB decompressed limit"));
                }
                out
            }
            other => return Err(format!("unsupported ZIP compression method {other} in {raw_name}")),
        };
        total_bytes = total_bytes
            .checked_add(decoded.len())
            .ok_or_else(|| "ZIP archive decompressed size overflow".to_string())?;
        if total_bytes > MAX_ARCHIVE_BYTES {
            return Err("ZIP archive exceeds 16 MB total decompressed limit".into());
        }
        entries.insert(raw_name.trim_start_matches('/').to_string(), decoded);
    }
    Ok(entries)
}

/// Validation report for one uploaded content pack.
#[derive(Clone, Debug)]
pub struct ContentPackReport {
    pub id: String,
    pub name: String,
    pub version: String,
    pub loaded: bool,
    pub problems: Vec<String>,
}

/// Loaded Career assets from `data/career/` (or `Mage.Server/src/main/resources/career/`)
/// merged with any valid content packs from `packs_dir`.
#[derive(Clone, Debug, Default)]
pub struct CareerData {
    pub dir: Option<PathBuf>,
    pub tiers: Vec<Value>,
    pub opponents: Vec<Value>,
    pub commander_tiers: Vec<Value>,
    pub commander_opponents: Vec<Value>,
    pub campaigns: Vec<Value>,
    pub puzzles: Vec<Value>,
    pub hordes: Vec<Value>,
    pub schemes: Vec<Value>,
    pub archenemy_encounters: Vec<Value>,
    pub thg_partners: Vec<Value>,
    pub thg_pairs: Vec<Value>,
    pub challenges: Vec<Value>,
    pub gauntlet: Value,
    pub jumpstart_packs: Vec<(String, Value)>,
    pub meta_library: Vec<Value>,
    pub starters: Vec<Value>,
    pub starter_cards: Map<String, Value>,
    pub cosmetics: Vec<Value>,
    pub levels: Vec<Value>,
    pub achievements: Vec<Value>,
    pub quests: Vec<Value>,
    pub rewards: Value,
    pub machines: Vec<Value>,
    pub styles: Map<String, Value>,
    pub decks: HashMap<String, Value>,
    pub pack_reports: Vec<ContentPackReport>,
}

impl CareerData {
    pub fn load_default(packs_dir: Option<&Path>) -> Self {
        let dir = resolve_career_dir();
        Self::load(dir.as_deref(), packs_dir)
    }

    pub fn load(dir: Option<&Path>, packs_dir: Option<&Path>) -> Self {
        let mut data = CareerData { dir: dir.map(Path::to_path_buf), ..CareerData::default() };
        let Some(root) = dir.filter(|d| d.is_dir()) else {
            return data;
        };

        let read_str = |rel: &str| -> Option<String> { std::fs::read_to_string(root.join(rel)).ok() };
        let read_json = |rel: &str| -> Option<Value> {
            let text = read_str(rel)?;
            serde_json::from_str(&text).ok()
        };

        // Load all .dck files into deck cache keyed by normalized relative path and basename
        collect_dck_files(root, root, &mut data.decks);

        // 1. Opponents (opponents.json)
        if let Some(opp_doc) = read_json("opponents.json") {
            if let Some(arr) = opp_doc.get("tiers").and_then(Value::as_array) {
                data.tiers = arr.clone();
            }
            if let Some(arr) = opp_doc.get("opponents").and_then(Value::as_array) {
                data.opponents = arr.clone();
            }
        }

        // 2. Commander opponents (commander-opponents.json)
        if let Some(cmd_doc) = read_json("commander-opponents.json") {
            if let Some(arr) = cmd_doc.get("tiers").and_then(Value::as_array) {
                data.commander_tiers = arr.clone();
            }
            if let Some(arr) = cmd_doc.get("opponents").and_then(Value::as_array) {
                data.commander_opponents = arr.clone();
            }
        }

        // 3. Campaigns (campaigns/index.json + campaigns/*.json)
        if let Some(Value::Array(index)) = read_json("campaigns/index.json") {
            for item in index {
                if let Some(cid) = item.as_str() {
                    if let Some(camp) = read_json(&format!("campaigns/{cid}.json")) {
                        data.campaigns.push(camp);
                    }
                }
            }
        }

        // 4. Puzzles (puzzles.json)
        if let Some(Value::Array(arr)) = read_json("puzzles.json") {
            data.puzzles = arr;
        }

        // 5. Hordes (hordes.json)
        if let Some(Value::Array(arr)) = read_json("hordes.json") {
            data.hordes = arr;
        }

        // 6. Archenemy (schemes.json)
        if let Some(scheme_doc) = read_json("schemes.json") {
            if let Some(arr) = scheme_doc.get("schemes").and_then(Value::as_array) {
                data.schemes = arr.clone();
            }
            if let Some(arr) = scheme_doc.get("encounters").and_then(Value::as_array) {
                data.archenemy_encounters = arr.clone();
            }
        }

        // 7. Two-Headed Giant (two-headed-giant.json)
        if let Some(thg_doc) = read_json("two-headed-giant.json") {
            if let Some(arr) = thg_doc.get("partners").and_then(Value::as_array) {
                data.thg_partners = arr.clone();
            }
            if let Some(arr) = thg_doc.get("pairs").and_then(Value::as_array) {
                data.thg_pairs = arr.clone();
            }
        }

        // 8. Weekly challenges (challenges.json)
        if let Some(Value::Array(arr)) = read_json("challenges.json") {
            data.challenges = arr;
        }

        // 9. Gauntlet (gauntlet.json + jumpstart.txt)
        if let Some(g) = read_json("gauntlet.json") {
            data.gauntlet = g;
        }
        if let Some(js) = read_str("jumpstart.txt") {
            data.jumpstart_packs = parse_jumpstart(&js);
        }

        // 10. Starters (starters/index.json + starters/*.dck)
        if let Some(Value::Array(arr)) = read_json("starters/index.json") {
            for entry in arr {
                let mut item = entry.clone();
                let file = entry.get("file").and_then(Value::as_str).unwrap_or("");
                let stem = Path::new(file).file_stem().and_then(|s| s.to_str()).unwrap_or(file);
                let id = entry.get("id").and_then(Value::as_str).unwrap_or(stem).to_string();
                if let Some(obj) = item.as_object_mut() {
                    obj.entry("id".to_string()).or_insert_with(|| json!(id));
                }
                if let Some(deck) = data.resolve_deck(&format!("starters/{file}")).or_else(|| data.resolve_deck(file)) {
                    let mut starter_entries = Vec::new();
                    for section in ["cards", "sideboard"] {
                        if let Some(cards) = deck.get(section).and_then(Value::as_array) {
                            for c in cards {
                                let cname = c.get("cardName").and_then(Value::as_str).unwrap_or("");
                                if cname.is_empty() {
                                    continue;
                                }
                                let rarity = if BASIC_NAMES.contains(&cname) { "land" } else { "common" };
                                starter_entries.push(json!({
                                    "setCode": c.get("setCode").and_then(Value::as_str).unwrap_or("FDN"),
                                    "cardNumber": c.get("cardNumber").and_then(Value::as_str).unwrap_or("1"),
                                    "name": cname,
                                    "rarity": rarity,
                                    "amount": c.get("amount").and_then(Value::as_i64).unwrap_or(1),
                                }));
                            }
                        }
                    }
                    data.starter_cards.insert(id.clone(), Value::Array(starter_entries));
                }
                data.starters.push(item);
            }
        }

        // 11. Cosmetics, Levels, Achievements, Quests, Rewards
        if let Some(Value::Array(arr)) = read_json("cosmetics.json") {
            data.cosmetics = arr;
        }
        if let Some(Value::Array(arr)) = read_json("levels.json") {
            data.levels = arr;
        }
        if let Some(Value::Array(arr)) = read_json("achievements.json") {
            data.achievements = arr;
        }
        if let Some(Value::Array(arr)) = read_json("quests.json") {
            data.quests = arr;
        }
        if let Some(r) = read_json("rewards.json") {
            data.rewards = r;
        }

        // 12. Capsule machines (machines/index.json + machines/*.json)
        if let Some(Value::Array(index)) = read_json("machines/index.json") {
            for idx_entry in index {
                let Some(mid) = idx_entry.get("id").and_then(Value::as_str) else { continue };
                if let Some(mut machine) = read_json(&format!("machines/{mid}.json")) {
                    if let Some(obj) = machine.as_object_mut() {
                        if let Some(wave) = idx_entry.get("wave").and_then(Value::as_i64) {
                            obj.entry("wave".to_string()).or_insert_with(|| json!(wave));
                        }
                        if let Some(archived) = idx_entry.get("archived").and_then(Value::as_bool) {
                            obj.entry("archived".to_string()).or_insert_with(|| json!(archived));
                        }
                        if let Some(Value::Array(sets)) = obj.get_mut("sets") {
                            for set in sets {
                                if let Some(set_obj) = set.as_object_mut() {
                                    if let Some(sid) = set_obj.get("id").and_then(Value::as_str).map(str::to_string) {
                                        set_obj
                                            .entry("reward".to_string())
                                            .or_insert_with(|| json!({ "kind": "sleeve", "id": format!("set-{sid}") }));
                                    }
                                }
                            }
                        }
                    }
                    index_machine_styles(&machine, &mut data.styles);
                    data.machines.push(machine);
                }
            }
            // Active machines first, then newest wave first (matching CareerCapsules.java)
            data.machines.sort_by(|a, b| {
                let aa = a.get("archived").and_then(Value::as_bool).unwrap_or(false);
                let ab = b.get("archived").and_then(Value::as_bool).unwrap_or(false);
                aa.cmp(&ab).then_with(|| {
                    let wa = a.get("wave").and_then(Value::as_i64).unwrap_or(0);
                    let wb = b.get("wave").and_then(Value::as_i64).unwrap_or(0);
                    wb.cmp(&wa)
                })
            });
        }

        // 13. Meta library (meta.json + campaigns/decks/<format>/*.dck)
        if let Some(meta_doc) = read_json("meta.json") {
            let formats: Vec<String> = meta_doc
                .get("formats")
                .and_then(Value::as_array)
                .map(|a| a.iter().filter_map(Value::as_str).map(str::to_string).collect())
                .unwrap_or_default();
            for fmt in formats {
                let fmt_dir = root.join("campaigns").join("decks").join(&fmt);
                let mut decks_list = Vec::new();
                if let Ok(entries) = std::fs::read_dir(&fmt_dir) {
                    let mut paths: Vec<PathBuf> = entries
                        .flatten()
                        .map(|e| e.path())
                        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("dck")))
                        .collect();
                    paths.sort();
                    for p in paths {
                        let fname = p.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or(&fname);
                        let rel = format!("{fmt}/{fname}");
                        let display = data
                            .resolve_deck(&rel)
                            .and_then(|d| d.get("name").and_then(Value::as_str).map(str::to_string))
                            .unwrap_or_else(|| stem.replace('-', " "));
                        decks_list.push(json!({
                            "file": rel,
                            "name": display,
                            "format": fmt,
                        }));
                    }
                }
                data.meta_library.push(json!({
                    "format": fmt,
                    "decks": decks_list,
                }));
            }
        }

        // 14. Apply uploaded content packs (.zip) from packs_dir
        if let Some(pdir) = packs_dir.filter(|d| d.is_dir()) {
            data.apply_content_packs(pdir);
        }

        data
    }

    fn apply_content_packs(&mut self, packs_dir: &Path) {
        let Ok(read_dir) = std::fs::read_dir(packs_dir) else { return };
        let mut zips: Vec<PathBuf> = read_dir
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("zip")))
            .collect();
        zips.sort();

        for zip_path in zips {
            let id = zip_path.file_stem().and_then(|s| s.to_str()).unwrap_or("pack").to_string();
            let mut report = ContentPackReport {
                id: id.clone(),
                name: id.clone(),
                version: "1.0".into(),
                loaded: false,
                problems: Vec::new(),
            };
            let bytes = match std::fs::read(&zip_path) {
                Ok(b) => b,
                Err(e) => {
                    report.problems.push(format!("Could not read pack: {e}"));
                    self.pack_reports.push(report);
                    continue;
                }
            };
            let entries = match load_zip_entries(&bytes) {
                Ok(e) => e,
                Err(e) => {
                    report.problems.push(e);
                    self.pack_reports.push(report);
                    continue;
                }
            };
            if let Some(manifest_bytes) = entries.get("pack.json").or_else(|| entries.get("manifest.json")) {
                if let Ok(m) = serde_json::from_slice::<Value>(manifest_bytes) {
                    if let Some(n) = m.get("name").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                        report.name = n.trim().to_string();
                    }
                    if let Some(v) = m.get("version").and_then(Value::as_str).filter(|s| !s.trim().is_empty()) {
                        report.version = v.trim().to_string();
                    }
                }
            }
            // Register .dck files from pack
            for (path, content) in &entries {
                if path.to_ascii_lowercase().ends_with(".dck") {
                    if let Ok(text) = std::str::from_utf8(content) {
                        let stem = Path::new(path).file_stem().and_then(|s| s.to_str()).unwrap_or("Pack Deck");
                        let deck = parse_dck(text, stem);
                        self.decks.insert(path.clone(), deck.clone());
                        if let Some(fname) = Path::new(path).file_name().and_then(|s| s.to_str()) {
                            self.decks.insert(fname.to_string(), deck);
                        }
                    }
                }
            }
            // Merge JSON arrays from content pack (puzzles, opponents, hordes, challenges, campaigns, cosmetics)
            let merge_array =
                |entries: &HashMap<String, Vec<u8>>, key: &str, target: &mut Vec<Value>, problems: &mut Vec<String>| {
                    if let Some(raw) = entries.get(key) {
                        match serde_json::from_slice::<Value>(raw) {
                            Ok(Value::Array(items)) => {
                                for item in items {
                                    let item_id = item.get("id").and_then(Value::as_str);
                                    if let Some(iid) = item_id {
                                        if let Some(slot) =
                                            target.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(iid))
                                        {
                                            *slot = item;
                                            continue;
                                        }
                                    }
                                    target.push(item);
                                }
                            }
                            Ok(_) => problems.push(format!("{key} must be a JSON array")),
                            Err(e) => problems.push(format!("Invalid JSON in {key}: {e}")),
                        }
                    }
                };
            merge_array(&entries, "puzzles.json", &mut self.puzzles, &mut report.problems);
            merge_array(&entries, "hordes.json", &mut self.hordes, &mut report.problems);
            merge_array(&entries, "challenges.json", &mut self.challenges, &mut report.problems);
            merge_array(&entries, "cosmetics.json", &mut self.cosmetics, &mut report.problems);
            merge_array(&entries, "achievements.json", &mut self.achievements, &mut report.problems);
            merge_array(&entries, "quests.json", &mut self.quests, &mut report.problems);
            if let Some(raw) = entries.get("opponents.json") {
                match serde_json::from_slice::<Value>(raw) {
                    Ok(doc) => {
                        if let Some(arr) = doc.get("opponents").and_then(Value::as_array) {
                            for item in arr {
                                let iid = item.get("id").and_then(Value::as_str);
                                if let Some(slot) = iid.and_then(|id| {
                                    self.opponents.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id))
                                }) {
                                    *slot = item.clone();
                                } else {
                                    self.opponents.push(item.clone());
                                }
                            }
                        }
                    }
                    Err(e) => report.problems.push(format!("Invalid JSON in opponents.json: {e}")),
                }
            }
            for (path, raw) in &entries {
                if path.starts_with("campaigns/") && path.ends_with(".json") && !path.ends_with("index.json") {
                    match serde_json::from_slice::<Value>(raw) {
                        Ok(camp) => {
                            let cid = camp.get("id").and_then(Value::as_str);
                            if let Some(slot) = cid.and_then(|id| {
                                self.campaigns.iter_mut().find(|x| x.get("id").and_then(Value::as_str) == Some(id))
                            }) {
                                *slot = camp;
                            } else {
                                self.campaigns.push(camp);
                            }
                        }
                        Err(e) => report.problems.push(format!("Invalid JSON in {path}: {e}")),
                    }
                }
            }
            report.loaded = report.problems.is_empty();
            if !report.problems.is_empty() {
                warn!("Content pack {} had problems: {:?}", report.id, report.problems);
            }
            self.pack_reports.push(report);
        }
    }

    /// Resolves a deck file reference (e.g. `anthousas-army.dck`, `meta:commander/starter.dck`,
    /// `pioneer/act1-boros-aggro.dck`, `white-1.dck`, `starters/ajani-valiant-protector.dck`).
    pub fn resolve_deck(&self, spec: &str) -> Option<Value> {
        let cleaned = spec.trim().trim_start_matches("meta:").trim_start_matches('/');
        if cleaned.is_empty() {
            return None;
        }
        let candidates = [
            cleaned.to_string(),
            format!("opponents/{cleaned}"),
            format!("campaigns/decks/{cleaned}"),
            format!("starters/{cleaned}"),
        ];
        for key in &candidates {
            if let Some(d) = self.decks.get(key) {
                return Some(d.clone());
            }
        }
        if let Some(fname) = Path::new(cleaned).file_name().and_then(|s| s.to_str()) {
            if let Some(d) = self.decks.get(fname) {
                return Some(d.clone());
            }
        }
        None
    }

    /// Resolves a deck file and returns its first non-basic card as `{ name, setCode, cardNumber }`.
    pub fn cover_of_deck(&self, spec: &str) -> Option<Value> {
        let deck = self.resolve_deck(spec)?;
        let cards = deck.get("cards").and_then(Value::as_array)?;
        for c in cards {
            let name = c.get("cardName").and_then(Value::as_str).unwrap_or("");
            if name.is_empty() || BASIC_NAMES.contains(&name) {
                continue;
            }
            let mut cover = Map::new();
            cover.insert("name".into(), json!(name));
            if let Some(sc) = c.get("setCode").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                cover.insert("setCode".into(), json!(sc));
            }
            if let Some(cn) = c.get("cardNumber").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                cover.insert("cardNumber".into(), json!(cn));
            }
            return Some(Value::Object(cover));
        }
        None
    }

    pub fn tier_info(&self, tier: i64) -> Option<&Value> {
        self.tiers.iter().find(|t| t.get("tier").and_then(Value::as_i64) == Some(tier))
    }

    pub fn commander_tier_info(&self, tier: i64) -> Option<&Value> {
        self.commander_tiers.iter().find(|t| t.get("tier").and_then(Value::as_i64) == Some(tier))
    }

    pub fn find_opponent(&self, id: &str) -> Option<&Value> {
        self.opponents.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn find_commander_opponent(&self, id: &str) -> Option<&Value> {
        self.commander_opponents.iter().find(|o| o.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn find_campaign(&self, id: &str) -> Option<&Value> {
        self.campaigns.iter().find(|c| c.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn find_campaign_node(&self, campaign_id: &str, node_id: &str) -> Option<(&Value, &Value, &Value)> {
        let camp = self.find_campaign(campaign_id)?;
        for chapter in camp.get("chapters").and_then(Value::as_array)? {
            for node in chapter.get("nodes").and_then(Value::as_array)? {
                if node.get("id").and_then(Value::as_str) == Some(node_id) {
                    return Some((camp, chapter, node));
                }
            }
        }
        None
    }

    pub fn find_puzzle(&self, id: &str) -> Option<&Value> {
        self.puzzles.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn daily_puzzle(&self, day: &str) -> Option<&Value> {
        if self.puzzles.is_empty() {
            return None;
        }
        let idx = day.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize)) % self.puzzles.len();
        self.puzzles.get(idx)
    }

    pub fn find_horde(&self, id: &str) -> Option<&Value> {
        self.hordes.iter().find(|h| h.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn find_archenemy_encounter(&self, id: &str) -> Option<&Value> {
        self.archenemy_encounters.iter().find(|e| e.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn find_thg_pair(&self, id: &str) -> Option<&Value> {
        self.thg_pairs.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn find_thg_partner(&self, id: &str) -> Option<&Value> {
        self.thg_partners.iter().find(|p| p.get("id").and_then(Value::as_str) == Some(id))
    }

    pub fn weekly_challenge(&self, week: &str) -> Option<&Value> {
        if self.challenges.is_empty() {
            return None;
        }
        let idx =
            week.bytes().fold(0usize, |acc, b| acc.wrapping_mul(31).wrapping_add(b as usize)) % self.challenges.len();
        self.challenges.get(idx)
    }

    pub fn gauntlet_boss(&self, floor: usize, commander: bool) -> Option<&Value> {
        let key = if commander {
            "commanderBosses"
        } else if floor >= self.gauntlet.get("maxWins").and_then(Value::as_u64).unwrap_or(8) as usize {
            "finalBosses"
        } else {
            "bosses"
        };
        let list = self.gauntlet.get(key).and_then(Value::as_array).filter(|a| !a.is_empty())?;
        list.get(floor.saturating_sub(1) % list.len())
    }

    /// Builds the in-memory `career-views` object matching `CareerViewsExport.java`
    /// (`starters`, `cosmetics`, `opponents`, `achievements`, `starterCards`, `styles`, `quests`, `machines`).
    pub fn build_views(&self) -> Value {
        // Order opponents by tier, rival last, raid last, highest measured win rate first (matching CareerService.ordered)
        let mut ordered: Vec<&Value> = self.opponents.iter().collect();
        ordered.sort_by(|a, b| {
            let ta = a.get("tier").and_then(Value::as_i64).unwrap_or(1);
            let tb = b.get("tier").and_then(Value::as_i64).unwrap_or(1);
            let ra = a.get("rival").is_some_and(Value::is_object);
            let rb = b.get("rival").is_some_and(Value::is_object);
            let da = a.get("raid").and_then(Value::as_bool).unwrap_or(false);
            let db = b.get("raid").and_then(Value::as_bool).unwrap_or(false);
            let ma = a.get("measured").and_then(Value::as_i64).unwrap_or(50);
            let mb = b.get("measured").and_then(Value::as_i64).unwrap_or(50);
            let ia = a.get("id").and_then(Value::as_str).unwrap_or("");
            let ib = b.get("id").and_then(Value::as_str).unwrap_or("");
            ta.cmp(&tb)
                .then_with(|| ra.cmp(&rb))
                .then_with(|| da.cmp(&db))
                .then_with(|| mb.cmp(&ma))
                .then_with(|| ia.cmp(ib))
        });

        let mut roster = Vec::with_capacity(ordered.len());
        for opp in &ordered {
            let tier = opp.get("tier").and_then(Value::as_i64).unwrap_or(1);
            let tinfo = self.tier_info(tier);
            let tier_name = tinfo.and_then(|t| t.get("name").and_then(Value::as_str)).unwrap_or("Apprentice");
            let ai_type = opp
                .get("aiType")
                .and_then(Value::as_str)
                .or_else(|| tinfo.and_then(|t| t.get("aiType").and_then(Value::as_str)))
                .unwrap_or("mad");
            let tier_twists = tinfo.and_then(|t| t.get("twists"));
            let opp_twists = opp.get("twists");
            let cover = opp
                .get("cover")
                .filter(|v| v.is_object())
                .cloned()
                .or_else(|| opp.get("deck").and_then(Value::as_str).and_then(|f| self.cover_of_deck(f)));
            let style = opponent_style(opp);
            let lists = opp.get("decks").and_then(Value::as_array).map(|a| a.len()).unwrap_or(1);
            let raid = opp.get("raid").and_then(Value::as_bool).unwrap_or(false);
            let pips = opponent_pips(opp, tier);
            let coins = win_coins(tier);

            let build_view = |nemesis: bool| -> Value {
                let mut v = Map::new();
                for field in ["id", "name", "colors", "tagline", "lines"] {
                    if let Some(val) = opp.get(field) {
                        v.insert(field.into(), val.clone());
                    }
                }
                v.insert("tier".into(), json!(tier));
                v.insert("tierName".into(), json!(tier_name));
                v.insert("wins".into(), json!(0));
                v.insert("unlocked".into(), json!(tier == 1));
                v.insert("winCoins".into(), json!(coins));
                if let Some(ref c) = cover {
                    v.insert("cover".into(), c.clone());
                }
                v.insert("pips".into(), json!(pips));
                v.insert("nemesis".into(), json!(nemesis));
                v.insert("bounty".into(), json!(if nemesis { 40 } else { 0 }));
                if let Some(rival) = opp.get("rival").filter(|r| r.is_object()) {
                    if let Some(ch) = rival.get("chapter") {
                        v.insert("rivalChapter".into(), ch.clone());
                    }
                    if let Some(before) = rival.get("before") {
                        v.insert("rivalBefore".into(), before.clone());
                    }
                }
                if raid {
                    v.insert("raid".into(), json!(true));
                }
                v.insert("lists".into(), json!(lists));
                v.insert("aiType".into(), json!(ai_type));
                let mut twists = combine_twists(tier_twists, opp_twists);
                if nemesis {
                    let edge = json!({ "lifeBonus": 3 });
                    twists = combine_twists(twists.as_ref(), Some(&edge));
                }
                if let Some(tw) = twists {
                    v.insert("twists".into(), tw);
                }
                if !style.is_empty() {
                    v.insert("style".into(), json!(style));
                }
                Value::Object(v)
            };

            let mut entry = Map::new();
            entry.insert("view".into(), build_view(false));
            entry.insert("nemesis".into(), build_view(true));
            if let Some(rival) = opp.get("rival").filter(|r| r.is_object()) {
                if let Some(ch) = rival.get("chapter").and_then(Value::as_i64) {
                    if ch > 1 {
                        if let Some(prev) = self.opponents.iter().find(|other| {
                            other.get("rival").and_then(|r| r.get("chapter")).and_then(Value::as_i64) == Some(ch - 1)
                        }) {
                            if let Some(pid) = prev.get("id").and_then(Value::as_str) {
                                entry.insert("after".into(), json!(pid));
                            }
                        }
                    }
                }
            }
            roster.push(Value::Object(entry));
        }

        let cosmetics = self.build_cosmetics_catalog();

        json!({
            "starters": &self.starters,
            "cosmetics": cosmetics,
            "opponents": roster,
            "achievements": &self.achievements,
            "starterCards": Value::Object(self.starter_cards.clone()),
            "styles": Value::Object(self.styles.clone()),
            "quests": &self.quests,
            "machines": &self.machines,
        })
    }

    /// Builds the full cosmetics catalog matching `CareerCosmetics.java` and `CareerCapsules.java`,
    /// including capsule machine items, capsule set sleeves (e.g. `set-storm`), and all sources.
    pub fn build_cosmetics_catalog(&self) -> Vec<Value> {
        let mut items: Vec<Value> = Vec::new();
        let mut by_key: HashMap<(String, String), usize> = HashMap::new();

        let make_source = |kind: &str, ref_val: Option<&str>, at: i64| -> Value {
            json!({
                "kind": kind,
                "ref": ref_val,
                "at": at,
            })
        };

        let push_source =
            |items: &mut [Value], by_key: &HashMap<(String, String), usize>, kind: &str, id: &str, src: Value| {
                if let Some(&idx) = by_key.get(&(kind.to_string(), id.to_string())) {
                    if let Some(obj) = items[idx].as_object_mut() {
                        let entry = obj.entry("sources".to_string()).or_insert_with(|| json!([]));
                        if let Some(arr) = entry.as_array_mut() {
                            arr.push(src);
                        }
                    }
                }
            };

        // 1. Base catalog entries from cosmetics.json
        for raw in &self.cosmetics {
            let mut item = raw.clone();
            let Some(obj) = item.as_object_mut() else { continue };
            let kind = obj.get("kind").and_then(Value::as_str).unwrap_or("").to_string();
            let id = obj.get("id").and_then(Value::as_str).unwrap_or("").to_string();
            if kind.is_empty() || id.is_empty() {
                continue;
            }
            let mut sources: Vec<Value> = obj.get("sources").and_then(Value::as_array).cloned().unwrap_or_default();
            if let Some(mastery) = obj.get("mastery").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                let rank = obj.get("rank").and_then(Value::as_i64).unwrap_or(0);
                sources.push(make_source("mastery", Some(mastery), rank));
            }
            if obj.get("free").and_then(Value::as_bool) == Some(true) {
                sources.push(make_source("free", None, 0));
            }
            if let Some(ladder) = obj.get("ladder").and_then(Value::as_str).filter(|s| !s.is_empty()) {
                sources.push(make_source("ladder", Some(ladder), 0));
            }
            let price = obj.get("price").and_then(Value::as_i64).unwrap_or(0);
            if price > 0 {
                sources.push(make_source("shop", None, price));
            }
            obj.insert("sources".into(), Value::Array(sources));
            let idx = items.len();
            items.push(item);
            by_key.entry((kind, id)).or_insert(idx);
        }

        // 2. Capsule machine items and set completion sleeves (CareerCapsules.catalogItems)
        for machine in &self.machines {
            let Some(mid) = machine.get("id").and_then(Value::as_str) else { continue };
            let machine_kind = machine.get("kind").and_then(Value::as_str).unwrap_or("cardstyle");
            let Some(sets) = machine.get("sets").and_then(Value::as_array) else { continue };
            for set in sets {
                let Some(set_id) = set.get("id").and_then(Value::as_str) else { continue };
                let capsule = set.get("capsule").cloned();
                if let Some(set_items) = set.get("items").and_then(Value::as_array) {
                    for raw_item in set_items {
                        let Some(id) = raw_item.get("id").and_then(Value::as_str) else { continue };
                        let item_kind = raw_item
                            .get("kind")
                            .and_then(Value::as_str)
                            .filter(|s| !s.is_empty())
                            .unwrap_or(machine_kind);
                        if by_key.contains_key(&(item_kind.to_string(), id.to_string())) {
                            continue;
                        }
                        let name = raw_item
                            .get("name")
                            .and_then(Value::as_str)
                            .or_else(|| raw_item.get("card").and_then(Value::as_str))
                            .unwrap_or(id);
                        let es = raw_item.get("es").and_then(Value::as_str).unwrap_or(name);
                        let rarity = raw_item.get("rarity").and_then(Value::as_str).unwrap_or("rare");
                        let mut obj = Map::new();
                        obj.insert("kind".into(), json!(item_kind));
                        obj.insert("id".into(), json!(id));
                        obj.insert("name".into(), json!(name));
                        obj.insert("es".into(), json!(es));
                        obj.insert("rarity".into(), json!(rarity));
                        if let Some(col) = raw_item.get("color").or(capsule.as_ref()) {
                            obj.insert("color".into(), col.clone());
                        }
                        for opt in ["dye", "shades", "light", "dark", "ring", "accent", "style"] {
                            if let Some(val) = raw_item.get(opt).filter(|v| !v.is_null()) {
                                obj.insert(opt.into(), val.clone());
                            }
                        }
                        if item_kind == "cardstyle" {
                            for opt in ["card", "treatment", "frameVariant", "finish", "layers"] {
                                if let Some(val) = raw_item.get(opt).filter(|v| !v.is_null()) {
                                    obj.insert(opt.into(), val.clone());
                                }
                            }
                        }
                        obj.insert("series".into(), json!(set_id));
                        obj.insert("sources".into(), json!([make_source("capsule", Some(mid), 0)]));
                        let idx = items.len();
                        items.push(Value::Object(obj));
                        by_key.insert((item_kind.to_string(), id.to_string()), idx);
                    }
                }
                let reward_kind =
                    set.get("reward").and_then(|r| r.get("kind")).and_then(Value::as_str).unwrap_or("sleeve");
                let reward_id = set
                    .get("reward")
                    .and_then(|r| r.get("id"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("set-{set_id}"));
                if !by_key.contains_key(&(reward_kind.to_string(), reward_id.clone())) {
                    let set_name = set.get("name").and_then(Value::as_str).unwrap_or(set_id);
                    let set_es = set.get("es").and_then(Value::as_str).unwrap_or(set_name);
                    let mut sleeve = Map::new();
                    sleeve.insert("kind".into(), json!(reward_kind));
                    sleeve.insert("id".into(), json!(reward_id));
                    sleeve.insert("name".into(), json!(set_name));
                    sleeve.insert("es".into(), json!(set_es));
                    sleeve.insert("rarity".into(), json!("mythic"));
                    if let Some(col) = capsule {
                        sleeve.insert("color".into(), col);
                    }
                    sleeve.insert("series".into(), json!(set_id));
                    sleeve.insert("sources".into(), json!([make_source("capsuleSet", Some(mid), 0)]));
                    let idx = items.len();
                    items.push(Value::Object(sleeve));
                    by_key.insert((reward_kind.to_string(), reward_id), idx);
                }
            }
        }

        // 3. Attach sources from machines, pet bond, levels, achievements, and campaigns
        for machine in &self.machines {
            let Some(mid) = machine.get("id").and_then(Value::as_str) else { continue };
            for key in ["reward", "title"] {
                if let Some(c) = machine.get(key) {
                    if let (Some(k), Some(id)) =
                        (c.get("kind").and_then(Value::as_str), c.get("id").and_then(Value::as_str))
                    {
                        push_source(&mut items, &by_key, k, id, make_source("capsule", Some(mid), 0));
                    }
                }
            }
        }
        // CareerPets.MYTHIC_BOND_TITLE ("mythic-bond") at CareerPets.MAX_TIER (5)
        push_source(&mut items, &by_key, "title", "mythic-bond", make_source("petBond", None, 5));

        for lvl in &self.levels {
            let level_num = lvl.get("level").and_then(Value::as_i64).unwrap_or(0);
            if let Some(c) = lvl.get("cosmetic") {
                if let (Some(k), Some(id)) =
                    (c.get("kind").and_then(Value::as_str), c.get("id").and_then(Value::as_str))
                {
                    push_source(&mut items, &by_key, k, id, make_source("level", None, level_num));
                }
            }
        }

        for ach in &self.achievements {
            let Some(aid) = ach.get("id").and_then(Value::as_str) else { continue };
            if let Some(c) = ach.get("cosmetic") {
                if let (Some(k), Some(id)) =
                    (c.get("kind").and_then(Value::as_str), c.get("id").and_then(Value::as_str))
                {
                    push_source(&mut items, &by_key, k, id, make_source("achievement", Some(aid), 0));
                }
            }
            if let Some(tiers) = ach.get("tiers").and_then(Value::as_array) {
                for (i, tier) in tiers.iter().enumerate() {
                    if let Some(c) = tier.get("cosmetic") {
                        if let (Some(k), Some(id)) =
                            (c.get("kind").and_then(Value::as_str), c.get("id").and_then(Value::as_str))
                        {
                            push_source(
                                &mut items,
                                &by_key,
                                k,
                                id,
                                make_source("achievement", Some(aid), (i + 1) as i64),
                            );
                        }
                    }
                }
            }
        }

        fn collect_cosmetics(val: &Value, found: &mut Vec<(String, String)>) {
            match val {
                Value::Array(arr) => {
                    for child in arr {
                        collect_cosmetics(child, found);
                    }
                }
                Value::Object(obj) => {
                    if let Some(one) = obj.get("cosmetic").and_then(Value::as_object) {
                        if let (Some(k), Some(id)) =
                            (one.get("kind").and_then(Value::as_str), one.get("id").and_then(Value::as_str))
                        {
                            found.push((k.to_string(), id.to_string()));
                        }
                    }
                    if let Some(many) = obj.get("cosmetics").and_then(Value::as_array) {
                        for item in many {
                            if let Some(c) = item.as_object() {
                                if let (Some(k), Some(id)) =
                                    (c.get("kind").and_then(Value::as_str), c.get("id").and_then(Value::as_str))
                                {
                                    found.push((k.to_string(), id.to_string()));
                                }
                            }
                        }
                    }
                    for (k, v) in obj {
                        if k != "cosmetic" && k != "cosmetics" {
                            collect_cosmetics(v, found);
                        }
                    }
                }
                _ => {}
            }
        }

        for camp in &self.campaigns {
            let Some(cid) = camp.get("id").and_then(Value::as_str) else { continue };
            let mut found = Vec::new();
            collect_cosmetics(camp, &mut found);
            for (k, id) in found {
                push_source(&mut items, &by_key, &k, &id, make_source("campaign", Some(cid), 0));
            }
        }

        items
    }
}

/// `CareerRules.winCoins(tier)`
pub fn win_coins(tier: i64) -> i64 {
    match tier {
        1 => 25,
        2 => 30,
        3 => 35,
        4 => 45,
        _ => 60,
    }
}

/// `CareerLadder.pips(opponent)`
pub fn opponent_pips(opp: &Value, tier: i64) -> i64 {
    match opp.get("measured").and_then(Value::as_i64) {
        Some(measured) => (1 + (90 - measured) / 18).clamp(1, 5),
        None => tier.clamp(1, 5),
    }
}

/// `CareerService.opponentView` personality tags
pub fn opponent_style(opp: &Value) -> Vec<&'static str> {
    let mut style = Vec::new();
    let Some(p) = opp.get("personality").and_then(Value::as_object) else {
        return style;
    };
    let agg = p.get("aggression").and_then(Value::as_i64).unwrap_or(0);
    if agg >= 40 {
        style.push("aggressive");
    } else if agg <= -20 {
        style.push("defensive");
    }
    let risk = p.get("risk").and_then(Value::as_i64).unwrap_or(0);
    if risk >= 40 {
        style.push("reckless");
    } else if risk <= -20 {
        style.push("careful");
    }
    let patience = p.get("patience").and_then(Value::as_i64).unwrap_or(0);
    if patience >= 40 {
        style.push("patient");
    }
    style
}

/// Combines two optional `CareerTwists` JSON objects, matching `CareerSetup.combine`.
pub fn combine_twists(first: Option<&Value>, second: Option<&Value>) -> Option<Value> {
    let a = first.and_then(Value::as_object);
    let b = second.and_then(Value::as_object);
    if a.is_none() && b.is_none() {
        return None;
    }
    let mut out = Map::new();
    let add_int = |out: &mut Map<String, Value>, key: &str| {
        let va = a.and_then(|m| m.get(key)).and_then(Value::as_i64).unwrap_or(0);
        let vb = b.and_then(|m| m.get(key)).and_then(Value::as_i64).unwrap_or(0);
        let sum = va + vb;
        if sum != 0 {
            out.insert(key.into(), json!(sum));
        }
    };
    add_int(&mut out, "lifeBonus");
    add_int(&mut out, "extraCards");
    add_int(&mut out, "extraLand");
    let start_life = b
        .and_then(|m| m.get("startingLife"))
        .and_then(Value::as_i64)
        .filter(|&v| v > 0)
        .or_else(|| a.and_then(|m| m.get("startingLife")).and_then(Value::as_i64).filter(|&v| v > 0));
    if let Some(sl) = start_life {
        out.insert("startingLife".into(), json!(sl));
    }
    let emblem = b
        .and_then(|m| m.get("emblem"))
        .and_then(Value::as_str)
        .or_else(|| a.and_then(|m| m.get("emblem")).and_then(Value::as_str));
    if let Some(em) = emblem.filter(|s| !s.is_empty()) {
        out.insert("emblem".into(), json!(em));
    }
    for arr_key in ["permanents", "timed", "phases"] {
        let mut items = Vec::new();
        if let Some(arr) = a.and_then(|m| m.get(arr_key)).and_then(Value::as_array) {
            items.extend(arr.iter().cloned());
        }
        if let Some(arr) = b.and_then(|m| m.get(arr_key)).and_then(Value::as_array) {
            items.extend(arr.iter().cloned());
        }
        if !items.is_empty() {
            out.insert(arr_key.into(), Value::Array(items));
        }
    }
    if out.is_empty() {
        None
    } else {
        Some(Value::Object(out))
    }
}

fn collect_dck_files(root: &Path, dir: &Path, out: &mut HashMap<String, Value>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_dck_files(root, &path, out);
        } else if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("dck")) {
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Deck");
            let deck = parse_dck(&text, stem);
            if let Ok(rel) = path.strip_prefix(root) {
                let rel_key = rel.to_string_lossy().replace('\\', "/");
                out.insert(rel_key.clone(), deck.clone());
                if let Some(sub) = rel_key.strip_prefix("campaigns/decks/") {
                    out.insert(sub.to_string(), deck.clone());
                }
                if let Some(sub) = rel_key.strip_prefix("opponents/") {
                    out.insert(sub.to_string(), deck.clone());
                }
            }
            if let Some(fname) = path.file_name().and_then(|s| s.to_str()) {
                out.entry(fname.to_string()).or_insert(deck);
            }
        }
    }
}

fn index_machine_styles(machine: &Value, styles: &mut Map<String, Value>) {
    let machine_kind = machine.get("kind").and_then(Value::as_str).unwrap_or("cardstyle");
    let Some(sets) = machine.get("sets").and_then(Value::as_array) else { return };
    for set in sets {
        let Some(items) = set.get("items").and_then(Value::as_array) else { continue };
        for item in items {
            let Some(id) = item.get("id").and_then(Value::as_str) else { continue };
            let kind = item.get("kind").and_then(Value::as_str).filter(|s| !s.is_empty()).unwrap_or(machine_kind);
            if let Some(card) = item.get("card").and_then(Value::as_str) {
                styles.insert(
                    id.to_string(),
                    json!({
                        "id": id,
                        "card": card,
                        "kind": kind,
                    }),
                );
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loads_real_career_assets_and_builds_views() {
        let dir = resolve_career_dir().expect("career dir should resolve in repo");
        let data = CareerData::load(Some(&dir), None);
        assert!(!data.opponents.is_empty(), "opponents.json should load");
        assert!(!data.commander_opponents.is_empty(), "commander-opponents.json should load");
        assert!(!data.campaigns.is_empty(), "campaigns should load");
        assert!(data.puzzles.len() >= 30, "puzzles.json should load");
        assert!(data.hordes.len() >= 5, "hordes.json should load");
        assert!(!data.schemes.is_empty(), "schemes.json should load");
        assert!(!data.archenemy_encounters.is_empty(), "archenemy encounters should load");
        assert!(!data.thg_partners.is_empty(), "2HG partners should load");
        assert!(!data.thg_pairs.is_empty(), "2HG pairs should load");
        assert!(!data.challenges.is_empty(), "challenges.json should load");
        assert!(!data.jumpstart_packs.is_empty(), "jumpstart.txt should load");
        assert!(!data.starters.is_empty(), "starters should load");
        assert!(!data.machines.is_empty(), "capsule machines should load");

        let views = data.build_views();
        assert!(views["starters"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(views["cosmetics"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(views["opponents"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(views["achievements"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(views["quests"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(views["machines"].as_array().is_some_and(|a| !a.is_empty()));
        assert!(views["starterCards"].as_object().is_some_and(|m| !m.is_empty()));
        assert!(views["styles"].as_object().is_some_and(|m| !m.is_empty()));

        // Opponent deck resolution works for both plain and meta: paths
        assert!(data.resolve_deck("anthousas-army.dck").is_some());
        assert!(data.resolve_deck("meta:commander/starter.dck").is_some());

        // Capsule machine sets and items are synthesized into the cosmetics catalog (e.g. set-storm sleeve)
        let cosmetics = views["cosmetics"].as_array().unwrap();
        let storm_sleeve = cosmetics
            .iter()
            .find(|c| c["kind"] == "sleeve" && c["id"] == "set-storm")
            .expect("set-storm sleeve should be in cosmetics catalog");
        assert_eq!(storm_sleeve["name"], json!("Storm Calligraphy"));
        assert_eq!(storm_sleeve["rarity"], json!("mythic"));
        assert_eq!(storm_sleeve["series"], json!("storm"));
        assert_eq!(storm_sleeve["sources"][0]["kind"], json!("capsuleSet"));
        assert!(
            cosmetics.iter().any(|c| c["kind"] == "cardstyle" && c["id"] == "storm-tendrils-of-agony"),
            "capsule cardstyle items should be in cosmetics catalog"
        );
    }

    #[test]
    fn parses_xmage_dck_with_sideboard() {
        let dck = "NAME:Test Burn\n4 [M15:155] Lightning Strike\n20 Mountain\nSB: 2 [RTR:101] Mizzium Mortars\n";
        let parsed = parse_dck(dck, "fallback");
        assert_eq!(parsed["name"], json!("Test Burn"));
        assert_eq!(parsed["cards"].as_array().unwrap().len(), 2);
        assert_eq!(parsed["sideboard"].as_array().unwrap().len(), 1);
        assert_eq!(parsed["cards"][0]["cardName"], json!("Lightning Strike"));
        assert_eq!(parsed["cards"][0]["setCode"], json!("M15"));
        assert_eq!(parsed["cards"][0]["cardNumber"], json!("155"));
    }

    #[test]
    fn load_zip_entries_rejects_oversized_entry_and_archive_bomb() {
        use flate2::write::DeflateEncoder;
        use flate2::Compression;
        use std::io::Write;

        fn build_zip(files: &[(&str, Vec<u8>, u32)]) -> Vec<u8> {
            let mut body = Vec::new();
            let mut cd = Vec::new();
            for (name, data, declared_uncomp) in files {
                let mut enc = DeflateEncoder::new(Vec::new(), Compression::fast());
                enc.write_all(data).unwrap();
                let comp = enc.finish().unwrap();
                let lfh_off = body.len() as u32;
                let nbytes = name.as_bytes();
                body.extend_from_slice(&[0x50, 0x4b, 0x03, 0x04]);
                body.extend_from_slice(&20u16.to_le_bytes());
                body.extend_from_slice(&0u16.to_le_bytes());
                body.extend_from_slice(&8u16.to_le_bytes());
                body.extend_from_slice(&0u32.to_le_bytes());
                body.extend_from_slice(&0u32.to_le_bytes());
                body.extend_from_slice(&(comp.len() as u32).to_le_bytes());
                body.extend_from_slice(&declared_uncomp.to_le_bytes());
                body.extend_from_slice(&(nbytes.len() as u16).to_le_bytes());
                body.extend_from_slice(&0u16.to_le_bytes());
                body.extend_from_slice(nbytes);
                body.extend_from_slice(&comp);

                cd.extend_from_slice(&[0x50, 0x4b, 0x01, 0x02]);
                cd.extend_from_slice(&20u16.to_le_bytes());
                cd.extend_from_slice(&20u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&8u16.to_le_bytes());
                cd.extend_from_slice(&0u32.to_le_bytes());
                cd.extend_from_slice(&0u32.to_le_bytes());
                cd.extend_from_slice(&(comp.len() as u32).to_le_bytes());
                cd.extend_from_slice(&declared_uncomp.to_le_bytes());
                cd.extend_from_slice(&(nbytes.len() as u16).to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u16.to_le_bytes());
                cd.extend_from_slice(&0u32.to_le_bytes());
                cd.extend_from_slice(&lfh_off.to_le_bytes());
                cd.extend_from_slice(nbytes);
            }
            let cd_off = body.len() as u32;
            let cd_len = cd.len() as u32;
            body.extend_from_slice(&cd);
            body.extend_from_slice(&[0x50, 0x4b, 0x05, 0x06]);
            body.extend_from_slice(&0u16.to_le_bytes());
            body.extend_from_slice(&0u16.to_le_bytes());
            body.extend_from_slice(&(files.len() as u16).to_le_bytes());
            body.extend_from_slice(&(files.len() as u16).to_le_bytes());
            body.extend_from_slice(&cd_len.to_le_bytes());
            body.extend_from_slice(&cd_off.to_le_bytes());
            body.extend_from_slice(&0u16.to_le_bytes());
            body
        }

        // Single entry lying about its header size (zip bomb > 2 MB decompressed)
        let big = vec![b'a'; 2 * 1024 * 1024 + 64];
        let bomb = build_zip(&[("big.json", big, 100)]);
        assert!(load_zip_entries(&bomb).is_err(), "entry over 2 MB decompressed must be rejected");

        // Cumulative archive exceeding 16 MB across 9 entries of 2 MB each
        let chunk = vec![b'b'; 2 * 1024 * 1024];
        let names = ["a1.txt", "a2.txt", "a3.txt", "a4.txt", "a5.txt", "a6.txt", "a7.txt", "a8.txt", "a9.txt"];
        let files: Vec<(&str, Vec<u8>, u32)> = names.iter().map(|n| (*n, chunk.clone(), chunk.len() as u32)).collect();
        let huge = build_zip(&files);
        assert!(load_zip_entries(&huge).is_err(), "archive over 16 MB cumulative must be rejected");

        // Small valid entry passes
        let ok = build_zip(&[("ok.txt", b"hello".to_vec(), 5)]);
        assert_eq!(load_zip_entries(&ok).unwrap().get("ok.txt").map(Vec::as_slice), Some(b"hello".as_slice()));
    }
}
