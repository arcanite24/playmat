//! Canonical ladder asset loader (`data/ladder/` with fallback to `Mage.Server/src/main/resources/ladder/`),
//! decoupled pilots (`pilots.json`), deterministic flex-slot mutation (`flex.json`),
//! playbooks (`playbooks.json`), League config (`league.json`), and color-coordinated `botLooks`.

use crate::career_content::parse_dck;
use crate::ladder::ratings::{Rating, MAX_RD, START_VOLATILITY};
use crate::ladder::seasons::{frame_for_bot, frame_for_rating, level_for_bot};
use crate::limited::is_basic_land_name;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use tracing::warn;

pub const ALL_FORMATS: [&str; 7] = ["standard", "pioneer", "modern", "commander", "pauper", "brawl", "legacy"];

/// Resolves the canonical ladder asset directory:
/// 1. `XMAGE_PLATFORM_LADDER_DIR` env var
/// 2. `/opt/xmage/data/ladder` (container path)
/// 3. `data/ladder` walking up from CWD
/// 4. `Mage.Server/src/main/resources/ladder` walking up from CWD (fallback before migration)
pub fn resolve_ladder_dir() -> Option<PathBuf> {
    if let Ok(env_dir) = std::env::var("XMAGE_PLATFORM_LADDER_DIR") {
        let trimmed = env_dir.trim();
        if !trimmed.is_empty() {
            let p = PathBuf::from(trimmed);
            if p.is_dir() {
                return Some(p);
            }
        }
    }
    let container = PathBuf::from("/opt/xmage/data/ladder");
    if container.join("bots.json").is_file() {
        return Some(container);
    }
    let cwd = std::env::current_dir().ok()?;
    for rel in ["data/ladder", "Mage.Server/src/main/resources/ladder"] {
        let mut dir = Some(cwd.as_path());
        for _ in 0..6 {
            let Some(base) = dir else { break };
            let candidate = base.join(rel);
            if candidate.join("bots.json").is_file() {
                return Some(candidate);
            }
            dir = base.parent();
        }
    }
    None
}

fn find_repo_subdir(rel: &str) -> Option<PathBuf> {
    let cwd = std::env::current_dir().ok()?;
    let mut dir = Some(cwd.as_path());
    for _ in 0..6 {
        let Some(base) = dir else { break };
        let candidate = base.join(rel);
        if candidate.exists() {
            return Some(candidate);
        }
        dir = base.parent();
    }
    None
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Persona {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub sleeve: Option<String>,
    #[serde(default)]
    pub playmat: Option<String>,
    #[serde(default)]
    pub frame: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pilot {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub sleeve: Option<String>,
    #[serde(default)]
    pub playmat: Option<String>,
    #[serde(default)]
    pub frame: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub emote_style: Option<String>,
    #[serde(default)]
    pub colors: String,
    #[serde(default)]
    pub archetypes: Vec<String>,
    #[serde(default)]
    pub formats: Vec<String>,
    #[serde(default)]
    pub skill_band: Option<[i64; 2]>,
    #[serde(default)]
    pub decks: Vec<String>,
}

impl Pilot {
    pub fn to_persona(&self) -> Persona {
        Persona {
            name: self.name.clone(),
            avatar: self.avatar.clone(),
            sleeve: self.sleeve.clone(),
            playmat: self.playmat.clone(),
            frame: self.frame.clone(),
            title: self.title.clone(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BotEntry {
    pub id: String,
    pub format: String,
    #[serde(default)]
    pub deck: String,
    #[serde(default)]
    pub deck_name: String,
    #[serde(default)]
    pub colors: String,
    #[serde(default)]
    pub kind: String,
    #[serde(default)]
    pub archetype: String,
    #[serde(default)]
    pub tier: String,
    #[serde(default)]
    pub family: String,
    #[serde(default)]
    pub playbook: Option<String>,
    #[serde(default)]
    pub tagline: Option<String>,
    #[serde(default)]
    pub key_cards: Vec<String>,
    #[serde(default)]
    pub queues: Vec<String>,
    #[serde(default = "default_skill")]
    pub skill: i64,
    #[serde(default)]
    pub search: String,
    #[serde(default)]
    pub ai: Option<String>,
    #[serde(default)]
    pub generation: i64,
    #[serde(default)]
    pub retired: bool,
    #[serde(default = "default_prior")]
    pub prior: f64,
    #[serde(default)]
    pub persona: Option<Persona>,
    #[serde(default)]
    pub rating: Option<f64>,
    #[serde(default)]
    pub rd: Option<f64>,
    #[serde(default)]
    pub games: Option<i64>,
    #[serde(default)]
    pub won: Option<i64>,
    #[serde(default)]
    pub drew: Option<i64>,
    #[serde(default)]
    pub lost: Option<i64>,
    #[serde(default)]
    pub sideboard_count: Option<usize>,
}

fn default_skill() -> i64 {
    5
}
fn default_prior() -> f64 {
    1200.0
}

impl BotEntry {
    pub fn plays(&self, queue: &str) -> bool {
        if self.retired {
            return false;
        }
        let bot_q = if queue == "bo3" || queue == "pod" { "open" } else { queue };
        self.queues.is_empty() || self.queues.iter().any(|q| q.eq_ignore_ascii_case(bot_q))
    }

    pub fn has_sideboard(&self) -> bool {
        match self.sideboard_count {
            Some(c) => c > 0,
            None => !matches!(self.format.as_str(), "commander" | "brawl"),
        }
    }

    pub fn start_rating(&self) -> Rating {
        if let (Some(r), Some(g)) = (self.rating, self.games) {
            if g > 0 {
                return Rating::new(r, self.rd.unwrap_or(MAX_RD), START_VOLATILITY);
            }
        }
        if let Some(r) = self.rating {
            return Rating::new(r, self.rd.unwrap_or(MAX_RD), START_VOLATILITY);
        }
        Rating::new(self.prior, MAX_RD, START_VOLATILITY)
    }

    pub fn deck_key(&self) -> &str {
        if !self.deck.is_empty() {
            &self.deck
        } else {
            &self.id
        }
    }

    pub fn effective_family(&self) -> String {
        if !self.family.trim().is_empty() {
            return self.family.trim().to_string();
        }
        // Fallback: derive shell family from deck path
        self.deck_key().to_string()
    }

    pub fn effective_archetype(&self) -> String {
        if !self.archetype.trim().is_empty() {
            return self.archetype.trim().to_lowercase();
        }
        infer_archetype_from_text(&format!("{} {}", self.deck_name, self.deck))
    }

    pub fn effective_tier(&self) -> String {
        if !self.tier.trim().is_empty() {
            return self.tier.trim().to_lowercase();
        }
        match self.kind.to_lowercase().as_str() {
            "meta" | "act3" => "meta".into(),
            "tier2" | "act2" => "tier2".into(),
            "rogue" => "rogue".into(),
            "budget" => "budget".into(),
            "brew" => "brew".into(),
            _ => "starter".into(),
        }
    }

    pub fn effective_ai_pin(&self) -> Option<String> {
        let raw = self.ai.as_deref().map(str::trim).filter(|s| !s.is_empty());
        if let Some(pin) = raw {
            return Some(pin.to_string());
        }
        None
    }
}

pub fn infer_archetype_from_text(text: &str) -> String {
    let low = text.to_lowercase();
    if low.contains("burn") {
        "burn".into()
    } else if low.contains("control") {
        "control".into()
    } else if low.contains("sacrifice") || low.contains("aristocrat") {
        "sacrifice".into()
    } else if low.contains("reanimat")
        || low.contains("goryo")
        || low.contains("grave")
        || low.contains("phoenix")
        || low.contains("greasefang")
        || low.contains("dredge")
    {
        "graveyard".into()
    } else if low.contains("combo") || low.contains("storm") || low.contains("living-end") || low.contains("rhinos") {
        "combo".into()
    } else if low.contains("ramp")
        || low.contains("landfall")
        || low.contains("tron")
        || low.contains("devotion")
        || low.contains("domain")
    {
        "ramp".into()
    } else if low.contains("tempo")
        || low.contains("prowess")
        || low.contains("spirits")
        || low.contains("skies")
        || low.contains("merfolk")
        || low.contains("rogue")
        || low.contains("spellementals")
    {
        "tempo".into()
    } else if low.contains("aggro")
        || low.contains("weenie")
        || low.contains("mono-red")
        || low.contains("red line")
        || low.contains("red deck wins")
        || low.contains("zoo")
        || low.contains("lizards")
    {
        "aggro".into()
    } else if low.contains("humans")
        || low.contains("vampires")
        || low.contains("angels")
        || low.contains("dragons")
        || low.contains("elves")
        || low.contains("goblins")
    {
        "tribal".into()
    } else {
        "midrange".into()
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
struct BotsFile {
    #[serde(default)]
    anchors: HashMap<String, String>,
    #[serde(default)]
    bots: Vec<BotEntry>,
    #[serde(default)]
    pilots: Vec<Pilot>,
}

#[derive(Debug, Clone, Default, Deserialize)]
struct PilotsFile {
    #[serde(default)]
    pilots: Vec<Pilot>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SideboardSwap {
    #[serde(default, rename = "in")]
    pub cards_in: HashMap<String, usize>,
    #[serde(default, rename = "out")]
    pub cards_out: HashMap<String, usize>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckPlaybook {
    #[serde(default)]
    pub profile: Option<String>,
    #[serde(default)]
    pub archetype: Option<String>,
    #[serde(default)]
    pub tagline: Option<String>,
    #[serde(default)]
    pub key_cards: Vec<String>,
    #[serde(default)]
    pub sideboard: HashMap<String, SideboardSwap>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct PlaybooksBundle {
    #[serde(default)]
    pub decks: HashMap<String, DeckPlaybook>,
}

impl PlaybooksBundle {
    pub fn deck(&self, playbook_id: &str) -> Option<&DeckPlaybook> {
        if playbook_id.is_empty() || playbook_id.starts_with("profile:") {
            return None;
        }
        let key = playbook_id.split('@').next().unwrap_or(playbook_id);
        self.decks.get(key)
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexPrinting {
    #[serde(default)]
    pub set_code: String,
    #[serde(default)]
    pub card_number: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct FlexCardSwap {
    #[serde(default, rename = "out")]
    pub card_out: String,
    #[serde(default, rename = "in")]
    pub card_in: String,
    #[serde(default = "default_one")]
    pub count: usize,
}

fn default_one() -> usize {
    1
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexPackage {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub targets: Vec<String>,
    #[serde(default)]
    pub archetypes: Vec<String>,
    #[serde(default)]
    pub colors: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub main_swap: Vec<FlexCardSwap>,
    #[serde(default)]
    pub sideboard_swap: Vec<FlexCardSwap>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FlexBundle {
    #[serde(default)]
    pub printings: HashMap<String, FlexPrinting>,
    #[serde(default)]
    pub packages: Vec<FlexPackage>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueSeasonEnd {
    #[serde(default)]
    pub packs: i64,
    #[serde(default)]
    pub mythic: i64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueFormatConfig {
    #[serde(default)]
    pub starters: Vec<String>,
    #[serde(default)]
    pub starter_count: usize,
    #[serde(default = "default_six")]
    pub packs: i64,
    #[serde(default)]
    pub mixed: bool,
}

fn default_six() -> i64 {
    6
}

impl LeagueFormatConfig {
    pub fn required_starters(&self) -> usize {
        if self.starter_count > 0 {
            self.starter_count
        } else {
            2
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LeagueConfig {
    #[serde(default)]
    pub start_wildcards: HashMap<String, i64>,
    #[serde(default)]
    pub season_end: HashMap<String, LeagueSeasonEnd>,
    #[serde(default)]
    pub formats: HashMap<String, LeagueFormatConfig>,
}

/// Complete loaded ladder data bundle (bots, pilots, playbooks, flex packages, league config, deck cache).
#[derive(Debug, Clone)]
pub struct LadderRoster {
    pub ladder_dir: Option<PathBuf>,
    pub anchors: HashMap<String, String>,
    pub bots: Vec<BotEntry>,
    pub bots_by_id: HashMap<String, usize>,
    pub pilots: Vec<Pilot>,
    pub playbooks: PlaybooksBundle,
    pub flex: FlexBundle,
    pub league: LeagueConfig,
    deck_fallback_dirs: Vec<PathBuf>,
}

impl LadderRoster {
    pub fn load(explicit_dir: Option<&Path>) -> Self {
        let ladder_dir = explicit_dir.map(PathBuf::from).or_else(resolve_ladder_dir);
        let mut deck_fallback_dirs = Vec::new();
        if let Some(d) = &ladder_dir {
            deck_fallback_dirs.push(d.clone());
        }
        for rel in [
            "data/ladder",
            "data/career/campaigns/decks",
            "Mage.Server/src/main/resources/ladder",
            "Mage.Server/src/main/resources/career/campaigns/decks",
        ] {
            if let Some(p) = find_repo_subdir(rel) {
                if !deck_fallback_dirs.contains(&p) {
                    deck_fallback_dirs.push(p);
                }
            }
        }

        let mut bots_file = BotsFile::default();
        if let Some(dir) = &ladder_dir {
            let p = dir.join("bots.json");
            if let Ok(raw) = std::fs::read_to_string(&p) {
                match serde_json::from_str::<BotsFile>(&raw) {
                    Ok(parsed) => bots_file = parsed,
                    Err(e) => warn!("Failed to parse {}: {e}", p.display()),
                }
            }
        }

        let mut pilots = bots_file.pilots;
        if let Some(dir) = &ladder_dir {
            let p = dir.join("pilots.json");
            if p.is_file() {
                if let Ok(raw) = std::fs::read_to_string(&p) {
                    match serde_json::from_str::<PilotsFile>(&raw) {
                        Ok(parsed) if !parsed.pilots.is_empty() => pilots = parsed.pilots,
                        Ok(_) => {}
                        Err(e) => warn!("Failed to parse {}: {e}", p.display()),
                    }
                }
            }
        }

        let mut playbooks = PlaybooksBundle::default();
        if let Some(dir) = &ladder_dir {
            let p = dir.join("playbooks.json");
            if let Ok(raw) = std::fs::read_to_string(&p) {
                match serde_json::from_str::<PlaybooksBundle>(&raw) {
                    Ok(parsed) => playbooks = parsed,
                    Err(e) => warn!("Failed to parse {}: {e}", p.display()),
                }
            }
        }

        let mut flex = FlexBundle::default();
        if let Some(dir) = &ladder_dir {
            let p = dir.join("flex.json");
            if p.is_file() {
                if let Ok(raw) = std::fs::read_to_string(&p) {
                    match serde_json::from_str::<FlexBundle>(&raw) {
                        Ok(parsed) => flex = parsed,
                        Err(e) => warn!("Failed to parse {}: {e}", p.display()),
                    }
                }
            }
        }

        let mut league = LeagueConfig::default();
        let league_candidates: Vec<PathBuf> = ladder_dir
            .iter()
            .map(|d| d.join("league.json"))
            .chain(find_repo_subdir("data/ladder/league.json"))
            .chain(find_repo_subdir("Mage.Server/src/main/resources/league/league.json"))
            .collect();
        for p in league_candidates {
            if p.is_file() {
                if let Ok(raw) = std::fs::read_to_string(&p) {
                    if let Ok(parsed) = serde_json::from_str::<LeagueConfig>(&raw) {
                        league = parsed;
                        break;
                    }
                }
            }
        }

        let mut bots = bots_file.bots;
        // Fallback: if no bots loaded from disk (e.g., isolated test env without repo), synthesize minimal roster
        if bots.is_empty() {
            bots = builtin_fallback_bots();
        }

        // If bots.json has zero brews, scan `<ladder_dir>/brews/<format>/*.dck` as fallback
        if !bots.iter().any(|b| b.effective_tier() == "brew") {
            if let Some(dir) = &ladder_dir {
                let brews_dir = dir.join("brews");
                if brews_dir.is_dir() {
                    bots.extend(scan_brews_fallback(&brews_dir));
                }
            }
        }

        // Enrich bots with sideboard counts when omitted and fallback pilots if pilots.json absent
        if pilots.is_empty() {
            pilots = synthesize_pilots_from_bots(&bots);
        }

        let mut bots_by_id = HashMap::with_capacity(bots.len());
        for (idx, bot) in bots.iter().enumerate() {
            bots_by_id.insert(bot.id.clone(), idx);
        }

        Self {
            ladder_dir,
            anchors: bots_file.anchors,
            bots,
            bots_by_id,
            pilots,
            playbooks,
            flex,
            league,
            deck_fallback_dirs,
        }
    }

    pub fn bot(&self, id: &str) -> Option<&BotEntry> {
        self.bots_by_id.get(id).and_then(|&idx| self.bots.get(idx))
    }

    /// Resolves a bot or decoupled pilot's cosmetic look by display name (for `PlayerLook` / `#676`).
    pub fn persona_look_by_name(&self, name: &str) -> Option<Value> {
        let key = name.trim();
        if key.is_empty() {
            return None;
        }
        if let Some(p) = self.pilots.iter().find(|p| p.name.eq_ignore_ascii_case(key)) {
            return Some(json!({
                "name": p.name,
                "avatar": p.avatar,
                "sleeve": p.sleeve,
                "cloth": p.playmat,
                "frame": p.frame,
                "title": p.title,
            }));
        }
        for b in &self.bots {
            if let Some(p) = &b.persona {
                if p.name.eq_ignore_ascii_case(key) {
                    return Some(json!({
                        "name": p.name,
                        "avatar": p.avatar,
                        "sleeve": p.sleeve,
                        "cloth": p.playmat,
                        "frame": p.frame,
                        "title": p.title,
                    }));
                }
            }
        }
        None
    }

    pub fn formats(&self) -> Vec<String> {
        let mut out = Vec::new();
        for f in ALL_FORMATS {
            if self.bots.iter().any(|b| !b.retired && b.format == f) {
                out.push(f.to_string());
            }
        }
        if out.is_empty() {
            out.extend(["standard", "pioneer", "modern", "pauper", "commander"].iter().map(|s| (*s).to_string()));
        }
        out
    }

    pub fn bots_for(&self, format: &str, queue: &str) -> Vec<&BotEntry> {
        let mut out: Vec<&BotEntry> = self
            .bots
            .iter()
            .filter(|b| b.format == format && b.plays(queue))
            .filter(|b| queue != "bo3" || b.has_sideboard())
            .collect();
        if out.is_empty() && queue == "bo3" {
            // Graceful fallback if no bot has explicit sideboard count in a small test roster
            out = self.bots.iter().filter(|b| b.format == format && b.plays(queue)).collect();
        }
        out.sort_by(|a, b| a.start_rating().rating.total_cmp(&b.start_rating().rating).then_with(|| a.id.cmp(&b.id)));
        out
    }

    /// Resolves and parses a bot deck `.dck` file into `DeckCardLists` JSON (`name`, `cards`, `sideboard`, `commanders`).
    pub fn load_deck(&self, deck_path: &str, fallback_name: &str, format: &str) -> Value {
        if let Some(file_path) = self.resolve_deck_file(deck_path) {
            if let Ok(text) = std::fs::read_to_string(&file_path) {
                let mut parsed = parse_dck(&text, fallback_name);
                if matches!(format, "commander" | "brawl") {
                    promote_sideboard_commander(&mut parsed);
                }
                if parsed.get("cards").and_then(Value::as_array).is_some_and(|a| !a.is_empty()) {
                    return parsed;
                }
            }
        }
        fallback_deck_for_format(format, fallback_name)
    }

    pub fn resolve_deck_file(&self, deck_path: &str) -> Option<PathBuf> {
        let rel = deck_path.trim().trim_start_matches('/');
        if rel.is_empty() {
            return None;
        }
        let mut candidates: Vec<PathBuf> = Vec::new();
        for base in &self.deck_fallback_dirs {
            if rel.starts_with("brews/") {
                candidates.push(base.join(rel));
            } else if let Some(rest) = rel.strip_prefix("ladder/") {
                candidates.push(base.join("decks").join(rest));
                candidates.push(base.join(rest));
            } else {
                candidates.push(base.join("decks").join(rel));
                candidates.push(base.join(rel));
            }
        }
        candidates.into_iter().find(|p| p.is_file())
    }

    /// Picks a decoupled pilot persona compatible with `bot` (matching deck/archetype/colors),
    /// rotating deterministically by `seed` and avoiding `avoid_names`.
    pub fn pick_pilot(&self, bot: &BotEntry, seed: u64, avoid_names: &HashSet<String>) -> Persona {
        let arch = bot.effective_archetype();
        let deck_ref = bot.deck_key();
        let mut candidates: Vec<&Pilot> = self
            .pilots
            .iter()
            .filter(|p| {
                !p.name.is_empty()
                    && !avoid_names.contains(&p.name.to_lowercase())
                    && (p.formats.is_empty() || p.formats.iter().any(|f| f == &bot.format))
                    && (p.decks.iter().any(|d| d == deck_ref)
                        || p.archetypes.iter().any(|a| a.eq_ignore_ascii_case(&arch)))
            })
            .collect();

        // Filter further by skill band when enough compatible pilots exist (skill 8 bosses prefer elite pilots)
        let band_matched: Vec<&Pilot> = if bot.skill >= 8 {
            let boss_pilots: Vec<&Pilot> =
                candidates.iter().copied().filter(|p| p.skill_band.is_some_and(|[_, hi]| hi >= 8)).collect();
            if !boss_pilots.is_empty() {
                boss_pilots
            } else {
                candidates.iter().copied().filter(|p| p.skill_band.is_none_or(|[lo, hi]| lo >= 5 && hi >= 7)).collect()
            }
        } else {
            candidates
                .iter()
                .copied()
                .filter(|p| p.skill_band.is_none_or(|[lo, hi]| bot.skill >= lo && bot.skill <= hi))
                .collect()
        };
        if !band_matched.is_empty() {
            candidates = band_matched;
        }

        // Broaden to color overlap if archetype match is empty
        if candidates.is_empty() && !bot.colors.is_empty() {
            candidates = self
                .pilots
                .iter()
                .filter(|p| {
                    !p.name.is_empty()
                        && !avoid_names.contains(&p.name.to_lowercase())
                        && shares_color(&p.colors, &bot.colors)
                })
                .collect();
        }
        if candidates.is_empty() {
            candidates = self
                .pilots
                .iter()
                .filter(|p| !p.name.is_empty() && !avoid_names.contains(&p.name.to_lowercase()))
                .collect();
        }
        if !candidates.is_empty() {
            let idx = (seed as usize) % candidates.len();
            return candidates[idx].to_persona();
        }
        bot.persona.clone().unwrap_or_else(|| Persona {
            name: if bot.deck_name.is_empty() { "Arena Challenger".into() } else { bot.deck_name.clone() },
            avatar: Some("wolf".into()),
            sleeve: Some(color_sleeve(&bot.colors).into()),
            playmat: Some(color_playmat(&bot.colors).into()),
            frame: Some(frame_for_rating(bot.start_rating().rating).into()),
            title: Some("challenger".into()),
        })
    }

    /// Deterministically mutates flex slots on `base_deck` using `flex.json`, returning
    /// `(mutated_deck, variant_label)`. Preserves exact maindeck/sideboard counts and copy limits.
    pub fn apply_flex_mutation(&self, base_deck: &Value, bot: &BotEntry, seed: u64) -> (Value, Option<String>) {
        if self.flex.packages.is_empty() {
            return (base_deck.clone(), None);
        }
        let deck_ref = bot.deck_key();
        let arch = bot.effective_archetype();
        // Targeted packages first, then archetype+color fallback
        let mut eligible: Vec<&FlexPackage> = self
            .flex
            .packages
            .iter()
            .filter(|pkg| pkg.format == bot.format && pkg.targets.iter().any(|t| t == deck_ref))
            .collect();
        if eligible.is_empty() {
            eligible = self
                .flex
                .packages
                .iter()
                .filter(|pkg| {
                    pkg.format == bot.format
                        && pkg.targets.is_empty()
                        && (pkg.archetypes.is_empty() || pkg.archetypes.iter().any(|a| a.eq_ignore_ascii_case(&arch)))
                        && (pkg.colors.is_empty() || colors_subset(&pkg.colors, &bot.colors))
                })
                .collect();
        }
        if eligible.is_empty() {
            return (base_deck.clone(), None);
        }

        // 25% of games keep the stock 75; 75% pick a deterministic flex package
        if seed.is_multiple_of(4) {
            return (base_deck.clone(), Some("stock".into()));
        }
        let pkg = eligible[(seed as usize / 4) % eligible.len()];
        let singleton = matches!(bot.format.as_str(), "commander" | "brawl");
        let copy_limit = if singleton { 1usize } else { 4usize };

        let mut mutated = base_deck.clone();
        let mut swapped_total = 0usize;
        if !pkg.main_swap.is_empty() {
            swapped_total += apply_zone_flex(&mut mutated, "cards", &pkg.main_swap, &self.flex.printings, copy_limit);
        }
        if !pkg.sideboard_swap.is_empty() && !singleton {
            swapped_total +=
                apply_zone_flex(&mut mutated, "sideboard", &pkg.sideboard_swap, &self.flex.printings, copy_limit);
        }
        if swapped_total > 0 {
            let label = if pkg.label.is_empty() { pkg.id.clone() } else { pkg.label.clone() };
            (mutated, Some(label))
        } else {
            (base_deck.clone(), Some("stock".into()))
        }
    }

    /// Builds a color-coordinated `userData` cosmetics object for an AI seat (`HOST_GAME.data.seats[i].userData`).
    pub fn bot_user_data(persona: &Persona, colors: &str, rating: f64) -> Value {
        Self::bot_user_data_with_skill(persona, colors, rating, 5)
    }

    /// Builds a skill-aware `userData` cosmetics object for an AI seat (`HOST_GAME.data.seats[i].userData`).
    /// `skill >= 8` Mythic Bosses wear the Mythic frame, an 85..=100 medallion level, and Archmage fallback title.
    pub fn bot_user_data_with_skill(persona: &Persona, colors: &str, rating: f64, skill: i64) -> Value {
        let sleeve = persona.sleeve.as_deref().filter(|s| !s.is_empty()).unwrap_or_else(|| color_sleeve(colors));
        let playmat = persona.playmat.as_deref().filter(|s| !s.is_empty()).unwrap_or_else(|| color_playmat(colors));
        let frame = if skill >= 8 {
            frame_for_bot(rating, skill)
        } else {
            persona.frame.as_deref().filter(|s| !s.is_empty()).unwrap_or_else(|| frame_for_bot(rating, skill))
        };
        let avatar = persona.avatar.as_deref().filter(|s| !s.is_empty()).unwrap_or("wolf");
        let title = if skill >= 8 {
            persona.title.as_deref().filter(|s| !s.is_empty()).unwrap_or("archmage")
        } else {
            persona.title.as_deref().unwrap_or("")
        };
        let level = level_for_bot(rating, skill);
        json!({
            "avatarId": 0,
            "avatar": avatar,
            "sleeve": sleeve,
            "playmat": playmat,
            "cloth": playmat,
            "frame": frame,
            "title": title,
            "level": level,
        })
    }

    /// Helper to build a `LadderOpponent` JSON view from a bot + resolved persona.
    pub fn opponent_view(bot: &BotEntry, persona: &Persona, opponent_kind: &str, ghost_owner: Option<&str>) -> Value {
        let rating = bot.start_rating().rating;
        let frame = if bot.skill >= 8 {
            frame_for_bot(rating, bot.skill)
        } else {
            persona.frame.as_deref().filter(|s| !s.is_empty()).unwrap_or_else(|| frame_for_bot(rating, bot.skill))
        };
        let title: Option<&str> = if bot.skill >= 8 {
            Some(persona.title.as_deref().filter(|s| !s.is_empty()).unwrap_or("archmage"))
        } else {
            persona.title.as_deref()
        };
        let mut v = json!({
            "botId": bot.id,
            "name": if persona.name.is_empty() { &bot.deck_name } else { &persona.name },
            "avatar": persona.avatar,
            "sleeve": persona.sleeve.as_deref().unwrap_or_else(|| color_sleeve(&bot.colors)),
            "playmat": persona.playmat.as_deref().unwrap_or_else(|| color_playmat(&bot.colors)),
            "frame": frame,
            "title": title,
            "deckName": bot.deck_name,
            "colors": bot.colors,
            "search": if bot.search.is_empty() { "half" } else { &bot.search },
            "skill": bot.skill,
            "boss": bot.skill >= 8,
            "archetype": bot.effective_archetype(),
            "tier": bot.effective_tier(),
            "tagline": bot.tagline.as_deref().unwrap_or(""),
            "keyCards": bot.key_cards,
            "deckHidden": false,
            "opponentKind": opponent_kind,
        });
        if let Some(owner) = ghost_owner {
            v["ghostOwner"] = json!(owner);
        }
        v
    }
}

fn apply_zone_flex(
    deck: &mut Value,
    zone: &str,
    swaps: &[FlexCardSwap],
    printings: &HashMap<String, FlexPrinting>,
    copy_limit: usize,
) -> usize {
    let Some(arr) = deck.get_mut(zone).and_then(Value::as_array_mut) else {
        return 0;
    };
    let mut changed = 0usize;
    for sw in swaps {
        if sw.card_out.is_empty() || sw.card_in.is_empty() || sw.count == 0 {
            continue;
        }
        let avail_out = count_card_in_array(arr, &sw.card_out);
        if avail_out == 0 {
            continue;
        }
        let avail_in = count_card_in_array(arr, &sw.card_in);
        let max_add = if is_basic_land_name(&sw.card_in) { sw.count } else { copy_limit.saturating_sub(avail_in) };
        let actual = sw.count.min(avail_out).min(max_add);
        if actual == 0 {
            continue;
        }
        remove_card_from_array(arr, &sw.card_out, actual);
        add_card_to_array(arr, &sw.card_in, actual, printings.get(&sw.card_in));
        changed += actual;
    }
    changed
}

pub fn count_card_in_array(arr: &[Value], name: &str) -> usize {
    let mut total = 0usize;
    for item in arr {
        if let Some(s) = item.as_str() {
            if s.eq_ignore_ascii_case(name) {
                total += 1;
            }
        } else if let Some(n) = item.get("cardName").or_else(|| item.get("name")).and_then(Value::as_str) {
            if n.eq_ignore_ascii_case(name) {
                let qty = item.get("amount").or_else(|| item.get("quantity")).and_then(Value::as_u64).unwrap_or(1);
                total += qty as usize;
            }
        }
    }
    total
}

pub fn remove_card_from_array(arr: &mut Vec<Value>, name: &str, mut count: usize) {
    let mut idx = 0usize;
    while idx < arr.len() && count > 0 {
        let matches = arr[idx].as_str().is_some_and(|s| s.eq_ignore_ascii_case(name))
            || arr[idx]
                .get("cardName")
                .or_else(|| arr[idx].get("name"))
                .and_then(Value::as_str)
                .is_some_and(|n| n.eq_ignore_ascii_case(name));
        if !matches {
            idx += 1;
            continue;
        }
        if arr[idx].is_string() {
            arr.remove(idx);
            count -= 1;
            continue;
        }
        let qty =
            arr[idx].get("amount").or_else(|| arr[idx].get("quantity")).and_then(Value::as_u64).unwrap_or(1) as usize;
        if qty <= count {
            arr.remove(idx);
            count -= qty;
        } else {
            let rem = qty - count;
            if let Some(obj) = arr[idx].as_object_mut() {
                obj.insert("amount".into(), json!(rem));
                obj.remove("quantity");
            }
            count = 0;
            idx += 1;
        }
    }
}

pub fn add_card_to_array(arr: &mut Vec<Value>, name: &str, count: usize, printing: Option<&FlexPrinting>) {
    if count == 0 {
        return;
    }
    for item in arr.iter_mut() {
        if let Some(obj) = item.as_object_mut() {
            if obj
                .get("cardName")
                .or_else(|| obj.get("name"))
                .and_then(Value::as_str)
                .is_some_and(|n| n.eq_ignore_ascii_case(name))
            {
                let qty =
                    obj.get("amount").or_else(|| obj.get("quantity")).and_then(Value::as_u64).unwrap_or(1) as usize;
                obj.insert("amount".into(), json!(qty + count));
                obj.remove("quantity");
                return;
            }
        }
    }
    let mut entry = serde_json::Map::new();
    entry.insert("cardName".into(), json!(name));
    entry.insert("amount".into(), json!(count));
    if let Some(p) = printing {
        if !p.set_code.is_empty() {
            entry.insert("setCode".into(), json!(p.set_code));
        }
        if !p.card_number.is_empty() {
            entry.insert("cardNumber".into(), json!(p.card_number));
        }
    }
    arr.push(Value::Object(entry));
}

fn promote_sideboard_commander(deck: &mut Value) {
    let has_cmdr = deck.get("commanders").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
    if has_cmdr {
        return;
    }
    let sb = deck.get("sideboard").and_then(Value::as_array).cloned().unwrap_or_default();
    if !sb.is_empty() {
        if let Some(obj) = deck.as_object_mut() {
            obj.insert("commanders".into(), Value::Array(sb));
            obj.insert("sideboard".into(), Value::Array(Vec::new()));
        }
    }
}

fn shares_color(a: &str, b: &str) -> bool {
    a.chars().any(|c| b.contains(c))
}

fn colors_subset(req: &str, deck_colors: &str) -> bool {
    req.chars().all(|c| !matches!(c, 'W' | 'U' | 'B' | 'R' | 'G') || deck_colors.contains(c))
}

pub fn color_sleeve(colors: &str) -> &'static str {
    if colors.len() >= 3 {
        "gold"
    } else if colors.contains('R') {
        "ember"
    } else if colors.contains('U') {
        "tide"
    } else if colors.contains('G') {
        "pine"
    } else if colors.contains('B') {
        "obsidian"
    } else if colors.contains('W') {
        "bone"
    } else {
        "slate"
    }
}

pub fn color_playmat(colors: &str) -> &'static str {
    if colors.len() >= 3 {
        "aurora"
    } else if colors.contains('U') {
        "indigo"
    } else if colors.contains('G') {
        "jade"
    } else if colors.contains('R') {
        "rose"
    } else if colors.contains('B') {
        "midnight"
    } else if colors.contains('W') {
        "sand"
    } else {
        "slate"
    }
}

fn synthesize_pilots_from_bots(bots: &[BotEntry]) -> Vec<Pilot> {
    let mut seen: HashMap<String, Pilot> = HashMap::new();
    for b in bots {
        let Some(p) = &b.persona else { continue };
        let name = p.name.trim();
        if name.is_empty() {
            continue;
        }
        let key = name.to_lowercase();
        let entry = seen.entry(key).or_insert_with(|| Pilot {
            id: format!("pilot-{}", name.to_lowercase().replace(' ', "-")),
            name: name.to_string(),
            avatar: p.avatar.clone(),
            sleeve: p.sleeve.clone(),
            playmat: p.playmat.clone(),
            frame: p.frame.clone(),
            title: p.title.clone(),
            emote_style: Some("friendly".into()),
            colors: b.colors.clone(),
            archetypes: Vec::new(),
            formats: Vec::new(),
            skill_band: None,
            decks: Vec::new(),
        });
        let arch = b.effective_archetype();
        if !entry.archetypes.contains(&arch) {
            entry.archetypes.push(arch);
        }
        if !entry.formats.contains(&b.format) {
            entry.formats.push(b.format.clone());
        }
        let dk = b.deck_key().to_string();
        if !entry.decks.contains(&dk) {
            entry.decks.push(dk);
        }
    }
    let mut out: Vec<Pilot> = seen.into_values().collect();
    out.sort_by(|a, b| a.name.cmp(&b.name));
    out
}

fn scan_brews_fallback(brews_dir: &Path) -> Vec<BotEntry> {
    let mut out = Vec::new();
    for fmt in ["standard", "modern", "pioneer", "pauper"] {
        let dir = brews_dir.join(fmt);
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) != Some("dck") {
                continue;
            }
            let slug = path.file_stem().and_then(|s| s.to_str()).unwrap_or("brew").to_string();
            let deck_rel = format!("brews/{fmt}/{slug}.dck");
            let deck_name = slug.replace(['-', '_'], " ");
            let arch = infer_archetype_from_text(&slug);
            for (skill, search, prior) in [(1, "quick", 1060.0), (3, "light", 1180.0), (5, "half", 1290.0)] {
                out.push(BotEntry {
                    id: format!("{fmt}-brew-{slug}-s{skill}"),
                    format: fmt.to_string(),
                    deck: deck_rel.clone(),
                    deck_name: deck_name.clone(),
                    colors: String::new(),
                    kind: "brew".into(),
                    archetype: arch.clone(),
                    tier: "brew".into(),
                    family: format!("{fmt}-brew-{slug}"),
                    playbook: Some(format!("profile:{arch}")),
                    tagline: Some("FNM Brew".into()),
                    key_cards: Vec::new(),
                    queues: vec!["open".into()],
                    skill,
                    search: search.into(),
                    ai: Some(if skill <= 3 {
                        "hide=1+samples=2+mulligan_net=1".into()
                    } else {
                        "hide=1+samples=4+mulligan_net=1+plans=1".into()
                    }),
                    generation: 3,
                    retired: false,
                    prior,
                    persona: None,
                    rating: Some(prior),
                    rd: Some(75.0),
                    games: Some(20),
                    won: Some(10),
                    drew: Some(0),
                    lost: Some(10),
                    sideboard_count: Some(15),
                });
            }
        }
    }
    out
}

fn builtin_fallback_bots() -> Vec<BotEntry> {
    let mut out = Vec::new();
    let specs = [
        ("ember", "Kira Ashborne", "Mono-Red Aggro", "R", "aggro", "starter", 1080.0, 1),
        ("skies", "Tamsin Greaves", "Azorius Tempo", "WU", "tempo", "starter", 1140.0, 3),
        ("vale", "Soren Ironvale", "Golgari Midrange", "BG", "midrange", "tier2", 1260.0, 5),
        ("spire", "Lyra Brightwell", "Azorius Control", "WU", "control", "meta", 1460.0, 7),
        ("burn", "Cato Ember", "Boros Burn", "RW", "burn", "budget", 1180.0, 3),
        ("grave", "Fiora Larkspur", "Dimir Reanimator", "UB", "graveyard", "rogue", 1320.0, 5),
    ];
    for fmt in ["standard", "pioneer", "modern", "pauper", "commander", "brawl", "legacy"] {
        for (slug, pname, dname, colors, arch, tier, rating, skill) in specs {
            out.push(BotEntry {
                id: format!("{fmt}-{slug}-s{skill}"),
                format: fmt.to_string(),
                deck: format!("{fmt}/{slug}.dck"),
                deck_name: dname.to_string(),
                colors: colors.to_string(),
                kind: tier.to_string(),
                archetype: arch.to_string(),
                tier: tier.to_string(),
                family: format!("{fmt}-f-{slug}"),
                playbook: Some(format!("profile:{arch}")),
                tagline: Some(format!("Ranked {fmt} {arch}")),
                key_cards: Vec::new(),
                queues: Vec::new(),
                skill,
                search: if skill <= 1 {
                    "quick"
                } else if skill <= 3 {
                    "light"
                } else if skill <= 5 {
                    "half"
                } else {
                    "full"
                }
                .into(),
                ai: Some("hide=1+samples=2+mulligan_net=1".into()),
                generation: 3,
                retired: false,
                prior: rating,
                persona: Some(Persona {
                    name: pname.into(),
                    avatar: Some("wolf".into()),
                    sleeve: Some(color_sleeve(colors).into()),
                    playmat: Some(color_playmat(colors).into()),
                    frame: Some(frame_for_rating(rating).into()),
                    title: Some("challenger".into()),
                }),
                rating: Some(rating),
                rd: Some(45.0),
                games: Some(40),
                won: Some(20),
                drew: Some(0),
                lost: Some(20),
                sideboard_count: Some(if matches!(fmt, "commander" | "brawl") { 0 } else { 15 }),
            });
        }
    }
    out
}

pub fn fallback_deck_for_format(format: &str, name: &str) -> Value {
    if matches!(format, "commander" | "brawl") {
        let mut cards = vec![
            json!({"cardName": "Mountain", "amount": 37}),
            json!({"cardName": "Sol Ring", "amount": 1}),
            json!({"cardName": "Arcane Signet", "amount": 1}),
        ];
        for (c, n) in [("Raging Goblin", 15), ("Goblin Piker", 15), ("Lightning Bolt", 15), ("Shock", 15)] {
            cards.push(json!({"cardName": c, "amount": n}));
        }
        return json!({
            "name": if name.is_empty() { "Krenko Ranked" } else { name },
            "commanders": [{"cardName": "Krenko, Mob Boss", "amount": 1}],
            "cards": cards,
            "sideboard": [],
        });
    }
    json!({
        "name": if name.is_empty() { "Mono-Red Aggro" } else { name },
        "cards": [
            {"cardName": "Mountain", "amount": 24},
            {"cardName": "Raging Goblin", "amount": 4},
            {"cardName": "Goblin Piker", "amount": 4},
            {"cardName": "Monastery Swiftspear", "amount": 4},
            {"cardName": "Hill Giant", "amount": 4},
            {"cardName": "Shivan Dragon", "amount": 4},
            {"cardName": "Lightning Bolt", "amount": 4},
            {"cardName": "Shock", "amount": 4},
            {"cardName": "Lava Spike", "amount": 4},
            {"cardName": "Searing Spear", "amount": 4},
        ],
        "sideboard": [
            {"cardName": "Shock", "amount": 4},
            {"cardName": "Lava Spike", "amount": 4},
            {"cardName": "Hill Giant", "amount": 4},
            {"cardName": "Mountain", "amount": 3},
        ],
    })
}
