//! `deckValidate` (docs/rust/Catalog.md): a deck against a format, as `DeckValidationService` does it. The formats
//! whose validation is `Constructed`'s, unchanged, are answered here from the rules the catalog exports (banned,
//! restricted and single cards, sets, rarities); the others (Commander, Brawl, Oathbreaker, limited…) are declined
//! and Java answers them. Commander brackets are worked out for every deck, as Java does.

use serde_json::{json, Value};
use sqlx::sqlite::SqlitePool;
use sqlx::Row as _;
use std::cmp::Ordering;
use std::collections::{HashMap, HashSet};

fn fold_card_name(name: &str) -> String {
    if name.is_ascii() {
        return name.to_string();
    }
    let mut out = String::with_capacity(name.len());
    for ch in name.chars() {
        match ch {
            'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'À' | 'Á' | 'Â' | 'Ã' | 'Ä' | 'Å' | 'Ā' | 'Ă' | 'Ą' => out.push('A'),
            'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ė' | 'ę' => out.push('e'),
            'È' | 'É' | 'Ê' | 'Ë' | 'Ē' | 'Ė' | 'Ę' => out.push('E'),
            'ì' | 'í' | 'î' | 'ï' | 'ī' => out.push('i'),
            'Ì' | 'Í' | 'Î' | 'Ï' | 'Ī' => out.push('I'),
            'ñ' | 'ń' => out.push('n'),
            'Ñ' | 'Ń' => out.push('N'),
            'ò' | 'ó' | 'ô' | 'ö' | 'õ' | 'ø' | 'ō' => out.push('o'),
            'Ò' | 'Ó' | 'Ô' | 'Õ' | 'Ö' | 'Ø' | 'Ō' => out.push('O'),
            'ù' | 'ú' | 'û' | 'ü' | 'ū' | 'ů' => out.push('u'),
            'Ù' | 'Ú' | 'Û' | 'Ü' | 'Ū' | 'Ů' => out.push('U'),
            'ý' | 'ÿ' => out.push('y'),
            'Ý' | 'Ÿ' => out.push('Y'),
            '’' | '‘' | 'ʼ' => out.push('\''),
            other => out.push(other),
        }
    }
    out
}

/// `Deck.MAX_CARDS_PER_DECK`
pub const MAX_CARDS_PER_DECK: usize = 2000;
/// `CommanderBrackets.MAX_LEVEL` and `ANY_AMOUNT`
const MAX_LEVEL: usize = 5;
const ANY_AMOUNT: usize = 99;

const GAME_CHANGERS: &str = "Game Changers";
const FAST_MANA_GAME_CHANGERS: &str = "Fast-Mana Game Changers";
const INFINITE_COMBOS: &str = "Early-game 2-Card Combos";
const MASS_LAND_DESTRUCTION: &str = "Mass Land Destruction";
const EXTRA_TURNS: &str = "Extra Turns";
/// `CommanderBrackets.GROUP_LIMITS`, for levels 0..5
const GROUP_LIMITS: [(&str, [usize; 6]); 5] = [
    (GAME_CHANGERS, [0, 0, 0, 3, 6, ANY_AMOUNT]),
    (FAST_MANA_GAME_CHANGERS, [0, 0, 0, 0, 3, ANY_AMOUNT]),
    (INFINITE_COMBOS, [0, 0, 0, 0, ANY_AMOUNT, ANY_AMOUNT]),
    (MASS_LAND_DESTRUCTION, [0, 0, 0, 0, 0, ANY_AMOUNT]),
    (EXTRA_TURNS, [0, 0, 0, 2, ANY_AMOUNT, ANY_AMOUNT]),
];

/// `DeckValidator.maxCopiesMap`: basic lands and the cards with their own limits
const MAX_COPIES: [(&str, usize); 27] = [
    ("Plains", usize::MAX),
    ("Island", usize::MAX),
    ("Swamp", usize::MAX),
    ("Mountain", usize::MAX),
    ("Forest", usize::MAX),
    ("Wastes", usize::MAX),
    ("Snow-Covered Plains", usize::MAX),
    ("Snow-Covered Island", usize::MAX),
    ("Snow-Covered Swamp", usize::MAX),
    ("Snow-Covered Mountain", usize::MAX),
    ("Snow-Covered Forest", usize::MAX),
    ("Snow-Covered Wastes", usize::MAX),
    ("Once More with Feeling", 1),
    ("Seven Dwarves", 7),
    ("Nazgul", 9),
    ("Nazgûl", 9),
    ("Cid, Timeless Artificer", usize::MAX),
    ("Dragon's Approach", usize::MAX),
    ("Hare Apparent", usize::MAX),
    ("Persistent Petitioners", usize::MAX),
    ("Rat Colony", usize::MAX),
    ("Relentless Rats", usize::MAX),
    ("Shadowborn Apostle", usize::MAX),
    ("Slime Against Humanity", usize::MAX),
    ("Sphinx's Approach", usize::MAX),
    ("Tempest Hawk", usize::MAX),
    ("Templar Knight", usize::MAX),
];

/// `Rarity.toString`
fn rarity_text(name: &str) -> &str {
    match name {
        "LAND" => "Land",
        "COMMON" => "Common",
        "UNCOMMON" => "Uncommon",
        "RARE" => "Rare",
        "MYTHIC" => "Mythic",
        "SPECIAL" => "Special",
        "BONUS" => "Bonus",
        other => other,
    }
}

/// `DeckValidatorErrorType`: sort order, and whether a deck with only such errors is partly valid
fn error_type(name: &str) -> (i32, bool) {
    match name {
        "PRIMARY" => (10, false),
        "DECK_SIZE" => (20, true),
        "BANNED" => (30, false),
        "WRONG_SET" => (40, false),
        _ => (50, false),
    }
}

/// The formats whose validator isn't `Constructed`'s but is small enough to answer here, as Java's own classes do
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Simple {
    /// `Freeform`: the main deck's size only
    Freeform,
    /// `FreeformUnlimited`: any deck
    FreeformUnlimited,
    /// `Limited`: the main deck's size, and the cards with a copy limit of their own (`maxCopiesMap`)
    Limited,
    /// `CanadianHighlander`: 100+ cards main deck, singleton (except basics / MAX_COPIES), banned list
    CanadianHighlander,
}

impl Simple {
    pub fn of(name: &str) -> Option<Simple> {
        match name {
            "Constructed - Freeform" => Some(Simple::Freeform),
            "Constructed - Freeform Unlimited" => Some(Simple::FreeformUnlimited),
            "Limited" => Some(Simple::Limited),
            "Variant Magic - Canadian Highlander" | "Constructed - Canadian Highlander" => {
                Some(Simple::CanadianHighlander)
            }
            _ => None,
        }
    }
}

/// Commander/Brawl/Oathbreaker/Tiny Leaders format variants validated natively in Rust.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CommanderKind {
    /// `Commander`, `DuelCommander`, `MTGO1v1Commander`, `PennyDreadfulCommander`: 100 cards, singleton, color identity, partners
    Commander,
    /// `FreeformCommander`: 100 cards, singleton, color identity, no bans, any creature or legendary commander
    FreeformCommander,
    /// `FreeformUnlimitedCommander`: any size, any copies, 1+ commanders, no bans or color identity restrictions
    FreeformUnlimitedCommander,
    /// `PauperCommander`: 100 cards, uncommon creature commander(s), common-only maindeck, singleton, color identity
    PauperCommander,
    /// `Oathbreaker`: 60 cards, planeswalker Oathbreaker + instant/sorcery Signature Spell, singleton, color identity
    Oathbreaker,
    /// `TinyLeaders`: 50 cards, singleton, color identity, non-land mana value <= 3
    TinyLeaders,
    /// `Brawl`: 60 cards, singleton, color identity, single legendary creature or planeswalker commander
    Brawl,
}

impl CommanderKind {
    pub fn of(name: &str) -> Option<CommanderKind> {
        match name {
            "Variant Magic - Commander"
            | "Constructed - Commander"
            | "Variant Magic - Duel Commander"
            | "Variant Magic - MTGO 1v1 Commander"
            | "Variant Magic - Penny Dreadful Commander" => Some(CommanderKind::Commander),
            "Variant Magic - Freeform Commander" => Some(CommanderKind::FreeformCommander),
            "Variant Magic - Freeform Unlimited Commander" => Some(CommanderKind::FreeformUnlimitedCommander),
            "Variant Magic - Pauper Commander" => Some(CommanderKind::PauperCommander),
            "Variant Magic - Oathbreaker" => Some(CommanderKind::Oathbreaker),
            "Variant Magic - Tiny Leaders" => Some(CommanderKind::TinyLeaders),
            "Variant Magic - Brawl" | "Constructed - Brawl" => Some(CommanderKind::Brawl),
            _ => None,
        }
    }
}

/// Bit flags exported in `CatalogExport.commanderFlags` (v4 catalog)
pub mod cmd_flags {
    pub const LEGENDARY: u32 = 1 << 0;
    pub const CREATURE: u32 = 1 << 1;
    pub const PLANESWALKER: u32 = 1 << 2;
    pub const VEHICLE: u32 = 1 << 3;
    pub const CAN_BE_COMMANDER: u32 = 1 << 4;
    pub const COMPANION: u32 = 1 << 5;
    pub const PARTNER: u32 = 1 << 6;
    pub const BACKGROUND: u32 = 1 << 7;
    pub const CHOOSE_BACKGROUND: u32 = 1 << 8;
    pub const DOCTORS_COMPANION: u32 = 1 << 9;
    pub const RULEBREAKER: u32 = 1 << 10;
    pub const PIPER: u32 = 1 << 11;
    pub const SPACECRAFT_PT: u32 = 1 << 12;
    pub const PARTNER_WITH: u32 = 1 << 13;
    pub const DOCTOR: u32 = 1 << 15;
}

pub struct Format {
    pub plain: bool,
    /// a format answered here though it isn't plain
    pub simple: Option<Simple>,
    /// a Commander/Brawl format answered natively when v4 catalog metadata is present
    pub commander: Option<CommanderKind>,
    title: String,
    short_name: String,
    deck_min: usize,
    set_codes: Vec<String>,
    banned: Vec<String>,
    restricted: Vec<String>,
    single: HashSet<String>,
    rarities: Vec<String>,
    banned_commander: Vec<String>,
    banned_partner: Vec<String>,
    banned_companion: Vec<String>,
}

pub struct Formats {
    formats: HashMap<String, Format>,
    game_changers: HashSet<String>,
    fast_mana_game_changers: HashSet<String>,
    /// "card1@card2", the names sorted
    combos: Vec<(String, String)>,
}

/// A card as `Deck.load` makes it: what validation reads of it.
#[derive(Debug, Clone)]
pub struct Card {
    pub name: String,
    pub set_code: String,
    pub rarity: String,
    pub extra_deck: bool,
    pub mass_land_destruction: bool,
    pub extra_turn: bool,
    pub identity: u8,
    pub commander_flags: u32,
    pub mana_value: i32,
    pub types: String,
    pub subtypes: String,
    pub changeling: bool,
    pub mana_cost_symbols: Vec<String>,
    pub has_activated_ability: bool,
}

/// A deck list entry (`DeckCardInfo`) as Gson reads it.
#[derive(Debug, Clone, Default)]
pub struct DeckEntry {
    pub name: Option<String>,
    pub set_code: Option<String>,
    pub number: Option<String>,
    pub amount: i64,
}

/// The deck (`DeckCardLists`): main and sideboard entries. None for a shape Gson wouldn't read the same way.
pub fn deck_lists(value: &Value) -> Option<(Vec<DeckEntry>, Vec<DeckEntry>)> {
    let deck = value.as_object()?;
    let list = |key: &str| -> Option<Vec<DeckEntry>> {
        match deck.get(key) {
            None => Some(Vec::new()),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| {
                    let entry = item.as_object()?;
                    let text = |key: &str| match entry.get(key) {
                        None | Some(Value::Null) => Some(None),
                        Some(Value::String(s)) => Some(Some(s.clone())),
                        Some(_) => None,
                    };
                    let amount = match entry.get("amount") {
                        None | Some(Value::Null) => 0,
                        Some(v) => {
                            let n = v.as_i64()?;
                            i32::try_from(n).ok()?;
                            n
                        }
                    };
                    Some(DeckEntry {
                        name: text("cardName")?,
                        set_code: text("setCode")?,
                        number: text("cardNumber")?,
                        amount,
                    })
                })
                .collect(),
            Some(_) => None,
        }
    };
    Some((list("cards")?, list("sideboard")?))
}

impl Formats {
    pub async fn load(pool: &SqlitePool) -> anyhow::Result<Formats> {
        let mut formats = HashMap::new();
        for r in sqlx::query("SELECT name, plain, title, short_name, deck_min FROM formats").fetch_all(pool).await? {
            let name: String = r.get(0);
            let simple = Simple::of(&name);
            let commander = CommanderKind::of(&name);
            formats.insert(
                name,
                Format {
                    plain: r.get::<i64, _>(1) != 0,
                    simple,
                    commander,
                    title: r.get::<Option<String>, _>(2).unwrap_or_default(),
                    short_name: r.get::<Option<String>, _>(3).unwrap_or_default(),
                    deck_min: r.get::<Option<i64>, _>(4).unwrap_or(0).max(0) as usize,
                    set_codes: Vec::new(),
                    banned: Vec::new(),
                    restricted: Vec::new(),
                    single: HashSet::new(),
                    rarities: Vec::new(),
                    banned_commander: Vec::new(),
                    banned_partner: Vec::new(),
                    banned_companion: Vec::new(),
                },
            );
        }
        for r in
            sqlx::query("SELECT format, set_code FROM format_sets ORDER BY format, position").fetch_all(pool).await?
        {
            if let Some(f) = formats.get_mut(&r.get::<String, _>(0)) {
                f.set_codes.push(r.get(1));
            }
        }
        for r in sqlx::query("SELECT format, list, name FROM format_cards ORDER BY format, list, position")
            .fetch_all(pool)
            .await?
        {
            let Some(f) = formats.get_mut(&r.get::<String, _>(0)) else { continue };
            let name: String = r.get(2);
            match r.get::<String, _>(1).as_str() {
                "banned" => f.banned.push(name),
                "restricted" => f.restricted.push(name),
                "single" => {
                    f.single.insert(name);
                }
                "rarity" => f.rarities.push(name),
                "banned_commander" => f.banned_commander.push(name),
                "banned_partner" => f.banned_partner.push(name),
                "banned_companion" => f.banned_companion.push(name),
                _ => {}
            }
        }
        let mut game_changers = HashSet::new();
        let mut fast_mana_game_changers = HashSet::new();
        let mut combos = Vec::new();
        for r in sqlx::query("SELECT list, value FROM brackets").fetch_all(pool).await? {
            let value: String = r.get(1);
            match r.get::<String, _>(0).as_str() {
                "gameChangers" => {
                    game_changers.insert(value);
                }
                "fastManaGameChangers" => {
                    fast_mana_game_changers.insert(value);
                }
                "combos" => {
                    if let Some((a, b)) = value.split_once('@') {
                        combos.push((a.to_string(), b.to_string()));
                    }
                }
                _ => {}
            }
        }
        Ok(Formats { formats, game_changers, fast_mana_game_changers, combos })
    }

    /// the cards whose other printings the checks look at: a rarity or set the format doesn't allow
    pub fn needs_printings(format: &Format, card: &Card) -> bool {
        let pauper_cmdr = format.commander == Some(CommanderKind::PauperCommander) && card.rarity != "COMMON";
        pauper_cmdr
            || (!format.rarities.is_empty() && !format.rarities.contains(&card.rarity))
            || (!format.set_codes.is_empty() && !format.set_codes.contains(&card.set_code))
    }

    pub fn get(&self, name: &str) -> Option<&Format> {
        self.formats.get(name)
    }

    pub fn set_codes(&self, name: &str) -> &[String] {
        self.formats.get(name).map(|f| f.set_codes.as_slice()).unwrap_or(&[])
    }

    /// `DeckValidationResult` for Constructed, Simple, and all Commander/Brawl/Oathbreaker/Tiny Leaders formats.
    pub fn validate(
        &self,
        deck_type: &str,
        format: &Format,
        cards: &[Card],
        sideboard: &[Card],
        printings_of: &HashMap<String, Vec<(String, String)>>,
    ) -> Option<Value> {
        if let Some(simple) = format.simple.filter(|_| !format.plain) {
            return Some(self.simple(deck_type, format, simple, cards, sideboard));
        }
        if let Some(kind) = format.commander.filter(|_| !format.plain) {
            return Some(self.validate_commander(deck_type, format, kind, cards, sideboard, printings_of));
        }
        let mut errors: Vec<Error> = Vec::new();
        let mut valid = true;
        let maindeck = cards.iter().filter(|c| !c.extra_deck).count();
        if maindeck < format.deck_min {
            errors.push(Error::new(
                "DECK_SIZE",
                "Deck",
                format!("Must contain at least {} cards: has only {} cards", format.deck_min, maindeck),
                false,
            ));
            valid = false;
        }
        if sideboard.len() > 15 {
            errors.push(Error::new(
                "DECK_SIZE",
                "Sideboard",
                format!("Must contain no more than 15 cards : has {} cards", sideboard.len()),
                false,
            ));
            valid = false;
        }
        let mut counts: Vec<(String, usize)> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for card in cards.iter().chain(sideboard) {
            let key = fold_card_name(&card.name);
            match index.get(&key) {
                Some(&i) => counts[i].1 += 1,
                None => {
                    index.insert(key.clone(), counts.len());
                    counts.push((key, 1));
                }
            }
        }
        let count = |name: &str| index.get(&fold_card_name(name)).map(|&i| counts[i].1);
        for (name, n) in &counts {
            let max = MAX_COPIES.iter().find(|(card, _)| fold_card_name(card) == *name).map(|(_, m)| *m).unwrap_or(4);
            if *n > max {
                errors.push(Error::new("OTHER", name, format!("Too many: {n}"), true));
                valid = false;
            }
        }
        for banned in &format.banned {
            if count(banned).is_some() {
                errors.push(Error::new("BANNED", banned, "Banned".into(), true));
                valid = false;
            }
        }
        for restricted in &format.restricted {
            if let Some(n) = count(restricted).filter(|n| *n > 1) {
                errors.push(Error::new("OTHER", restricted, format!("Restricted amount: {n}"), true));
                valid = false;
            }
        }
        let none = Vec::new();
        let has_group = |errors: &[Error], group: &str| errors.iter().any(|e| e.group == group);
        if !format.rarities.is_empty() {
            for card in cards.iter().chain(sideboard) {
                if format.rarities.contains(&card.rarity) {
                    continue;
                }
                let legal =
                    printings_of.get(&card.name).unwrap_or(&none).iter().any(|(_, r)| format.rarities.contains(r));
                if !legal {
                    if !has_group(&errors, &card.name) {
                        errors.push(Error::new(
                            "OTHER",
                            &card.name,
                            format!("Invalid rarity: {}", rarity_text(&card.rarity)),
                            true,
                        ));
                    }
                    valid = false;
                }
            }
        }
        let set_allowed = |code: &str| format.set_codes.is_empty() || format.set_codes.iter().any(|c| c == code);
        for card in cards.iter().chain(sideboard) {
            if set_allowed(&card.set_code) {
                continue;
            }
            let legal = printings_of.get(&card.name).unwrap_or(&none).iter().any(|(set, _)| set_allowed(set))
                || format.single.contains(&card.name);
            if !legal {
                if !has_group(&errors, &card.name) {
                    errors.push(Error::new("WRONG_SET", &card.name, format!("Invalid set: {}", card.set_code), true));
                }
                valid = false;
            }
        }

        Some(self.result(deck_type, format, errors, valid, cards, sideboard))
    }

    /// Commander, Freeform Commander, Freeform Unlimited Commander, Pauper Commander, Oathbreaker,
    /// Tiny Leaders, Duel Commander, and Brawl validation matching XMage's validator classes.
    fn validate_commander(
        &self,
        deck_type: &str,
        format: &Format,
        kind: CommanderKind,
        cards: &[Card],
        sideboard: &[Card],
        printings_of: &HashMap<String, Vec<(String, String)>>,
    ) -> Value {
        let mut errors: Vec<Error> = Vec::new();
        let mut valid = true;

        if kind == CommanderKind::FreeformUnlimitedCommander {
            if sideboard.is_empty() {
                errors.push(Error::new(
                    "PRIMARY",
                    "Commander",
                    "Sideboard must contain at least one commander".into(),
                    false,
                ));
                valid = false;
            }
            return self.result(deck_type, format, errors, valid, cards, sideboard);
        }

        // Separate optional companion (up to 1) from commanders in the sideboard
        let mut commanders: Vec<&Card> = Vec::new();
        let mut companion: Option<&Card> = None;
        if kind == CommanderKind::Oathbreaker {
            if sideboard.len() == 2 {
                commanders.extend(sideboard.iter());
            } else {
                errors.push(Error::new(
                    "PRIMARY",
                    "Oathbreaker",
                    "Sideboard must contain 1 Oathbreaker planeswalker and 1 Signature Spell".into(),
                    false,
                ));
                valid = false;
            }
        } else {
            let max_commanders = if kind == CommanderKind::Brawl { 1 } else { 2 };
            for card in sideboard {
                let is_comp = card.commander_flags & cmd_flags::COMPANION != 0;
                if is_comp && companion.is_none() && sideboard.len() > 1 {
                    companion = Some(card);
                } else {
                    commanders.push(card);
                }
            }
            if commanders.is_empty() || commanders.len() > max_commanders {
                let (group, msg) = if kind == CommanderKind::Brawl {
                    ("Brawl", "Sideboard must contain only the brawler and up to 1 companion")
                } else {
                    ("Commander", "Sideboard must contain only the commander(s) and up to 1 companion")
                };
                errors.push(Error::new("PRIMARY", group, msg.into(), false));
                valid = false;
            }
            if let Some(comp) = companion {
                if format.banned_companion.iter().any(|b| b == &comp.name) {
                    errors.push(Error::new("BANNED", &comp.name, format!("Companion banned ({})", comp.name), true));
                    valid = false;
                }
            }
        }

        let maindeck_size = cards.iter().filter(|c| !c.extra_deck).count();
        let total_size = maindeck_size + commanders.len();
        let target_size = match kind {
            CommanderKind::Brawl => format.deck_min.max(60),
            CommanderKind::Oathbreaker => 60,
            CommanderKind::TinyLeaders => 50,
            CommanderKind::Commander | CommanderKind::FreeformCommander | CommanderKind::PauperCommander => 100,
            CommanderKind::FreeformUnlimitedCommander => 0,
        };
        if total_size != target_size {
            errors.push(Error::new(
                "DECK_SIZE",
                "Deck",
                format!("Must contain {target_size} cards: has {total_size} cards"),
                false,
            ));
            valid = false;
        }

        // Singleton count check (respecting basic lands & Relentless Rats / etc., folding diacritics like Nazgûl/Nazgul)
        let mut counts: Vec<(String, usize)> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for card in cards.iter().chain(sideboard) {
            let key = fold_card_name(&card.name);
            match index.get(&key) {
                Some(&i) => counts[i].1 += 1,
                None => {
                    index.insert(key.clone(), counts.len());
                    counts.push((key, 1));
                }
            }
        }
        let count = |name: &str| index.get(&fold_card_name(name)).map(|&i| counts[i].1);
        for (name, n) in &counts {
            let max = MAX_COPIES.iter().find(|(card, _)| fold_card_name(card) == *name).map(|(_, m)| *m).unwrap_or(1);
            if *n > max {
                errors.push(Error::new("OTHER", name, format!("Too many: {n}"), true));
                valid = false;
            }
        }
        if kind != CommanderKind::FreeformCommander {
            for banned in &format.banned {
                if count(banned).is_some() {
                    errors.push(Error::new("BANNED", banned, "Banned".into(), true));
                    valid = false;
                }
            }
        }

        // Oathbreaker role check: 1 Planeswalker + 1 Instant/Sorcery signature spell
        if kind == CommanderKind::Oathbreaker && commanders.len() == 2 {
            let is_pw = |c: &Card| {
                c.commander_flags & cmd_flags::PLANESWALKER != 0
                    || c.types.to_ascii_uppercase().contains("PLANESWALKER")
            };
            let is_sig = |c: &Card| {
                let t = c.types.to_ascii_uppercase();
                t.contains("INSTANT") || t.contains("SORCERY")
            };
            let pw_count = commanders.iter().filter(|c| is_pw(c)).count();
            let sig_count = commanders.iter().filter(|c| is_sig(c)).count();
            if pw_count != 1 || sig_count != 1 {
                errors.push(Error::new(
                    "PRIMARY",
                    "Oathbreaker",
                    "Oathbreaker requires 1 Planeswalker and 1 Instant or Sorcery signature spell".into(),
                    false,
                ));
                valid = false;
            }
        }

        // Partner pair validation for 2 commanders (non-Oathbreaker)
        if kind != CommanderKind::Oathbreaker && commanders.len() == 2 {
            let (c1, c2) = (commanders[0], commanders[1]);
            let f1 = c1.commander_flags;
            let f2 = c2.commander_flags;
            let has_partner_flag = |f: u32| f & (cmd_flags::PARTNER | cmd_flags::PIPER | cmd_flags::RULEBREAKER) != 0;
            let partner_ok = (has_partner_flag(f1) && has_partner_flag(f2))
                || (f1 & cmd_flags::PARTNER_WITH != 0 && f2 & cmd_flags::PARTNER_WITH != 0)
                || (f1 & cmd_flags::CHOOSE_BACKGROUND != 0 && f2 & cmd_flags::BACKGROUND != 0)
                || (f2 & cmd_flags::CHOOSE_BACKGROUND != 0 && f1 & cmd_flags::BACKGROUND != 0)
                || (f1 & cmd_flags::DOCTOR != 0 && f2 & cmd_flags::DOCTORS_COMPANION != 0)
                || (f2 & cmd_flags::DOCTOR != 0 && f1 & cmd_flags::DOCTORS_COMPANION != 0);
            if !partner_ok {
                errors.push(Error::new("PRIMARY", &c1.name, format!("Invalid commander pair ({})", c1.name), true));
                errors.push(Error::new("PRIMARY", &c2.name, format!("Invalid commander pair ({})", c2.name), true));
                valid = false;
            }
        }

        let mut color_identity = 0u8;
        let has_piper = commanders.iter().any(|c| c.commander_flags & cmd_flags::PIPER != 0);
        for c in &commanders {
            color_identity |= c.identity;
            let f = c.commander_flags;
            if format.banned_commander.iter().any(|b| b == &c.name) {
                let label = if kind == CommanderKind::Brawl { "Brawler banned" } else { "Commander banned" };
                errors.push(Error::new("PRIMARY", &c.name, format!("{label} ({})", c.name), true));
                valid = false;
            }
            if kind == CommanderKind::Oathbreaker {
                continue;
            }
            let legal_commander = match kind {
                CommanderKind::Brawl => {
                    (f & cmd_flags::LEGENDARY != 0 && f & cmd_flags::CREATURE != 0)
                        || f & cmd_flags::PLANESWALKER != 0
                        || f & (cmd_flags::CAN_BE_COMMANDER | cmd_flags::RULEBREAKER) != 0
                }
                CommanderKind::FreeformCommander => {
                    f & (cmd_flags::CREATURE | cmd_flags::LEGENDARY | cmd_flags::RULEBREAKER) != 0
                }
                CommanderKind::PauperCommander => {
                    let is_creature = f & cmd_flags::CREATURE != 0 || c.types.to_ascii_uppercase().contains("CREATURE");
                    let uncommon = c.rarity == "UNCOMMON"
                        || printings_of.get(&c.name).is_some_and(|ps| ps.iter().any(|(_, r)| r == "UNCOMMON"));
                    (is_creature && uncommon) || f & cmd_flags::RULEBREAKER != 0
                }
                CommanderKind::Commander | CommanderKind::TinyLeaders => {
                    f & (cmd_flags::CAN_BE_COMMANDER | cmd_flags::RULEBREAKER | cmd_flags::PIPER) != 0
                        || (f & cmd_flags::LEGENDARY != 0
                            && (f & (cmd_flags::CREATURE | cmd_flags::VEHICLE | cmd_flags::SPACECRAFT_PT) != 0))
                        || (commanders.len() == 2 && f & cmd_flags::BACKGROUND != 0)
                }
                CommanderKind::Oathbreaker | CommanderKind::FreeformUnlimitedCommander => true,
            };
            if !legal_commander {
                let msg = match kind {
                    CommanderKind::Brawl => format!("Brawler Invalid ({})", c.name),
                    CommanderKind::FreeformCommander => format!(
                        "For Freeform Commander, the commander must be a creature or be legendary. Yours was: {}",
                        c.name
                    ),
                    CommanderKind::PauperCommander => {
                        format!("Pauper Commander must be an uncommon creature ({})", c.name)
                    }
                    _ => format!("Commander invalid ({})", c.name),
                };
                errors.push(Error::new("PRIMARY", &c.name, msg, true));
                valid = false;
            }
            if commanders.len() == 2 && format.banned_partner.iter().any(|b| b == &c.name) {
                errors.push(Error::new("PRIMARY", &c.name, format!("Commander Partner banned ({})", c.name), true));
                valid = false;
            }
        }

        if !valid {
            return self.result(deck_type, format, errors, false, cards, sideboard);
        }

        // Prismatic Piper allows choosing 1 extra color not already in commander identity
        let mut effective_identity = color_identity;
        if has_piper {
            let mut extra_colors = 0u8;
            for card in cards.iter().chain(sideboard) {
                extra_colors |= card.identity & !color_identity;
            }
            if extra_colors.count_ones() <= 1 {
                effective_identity |= extra_colors;
            }
        }

        // Color identity check (exact FilterMana::toString formatting: "{W}{U}{B}{R}{G}")
        let fmt_mana = |bits: u8| -> String {
            let mut s = String::new();
            for (bit, sym) in [(1, "{W}"), (2, "{U}"), (4, "{B}"), (8, "{R}"), (16, "{G}")] {
                if bits & bit != 0 {
                    s.push_str(sym);
                }
            }
            s
        };
        for card in cards.iter().chain(sideboard) {
            let restricted = card.identity & !effective_identity;
            if restricted != 0 {
                errors.push(Error::new(
                    "OTHER",
                    &card.name,
                    format!(
                        "Invalid color identity (includes {}, but your commander(s) allow only {})",
                        fmt_mana(restricted),
                        fmt_mana(effective_identity)
                    ),
                    true,
                ));
                valid = false;
            }
        }

        // Tiny Leaders: all cards must have mana value <= 3
        if kind == CommanderKind::TinyLeaders {
            for card in cards.iter().chain(sideboard) {
                if card.mana_value > 3 {
                    errors.push(Error::new(
                        "OTHER",
                        &card.name,
                        format!("Invalid mana value ({}): Tiny Leaders allows 3 or less", card.mana_value),
                        true,
                    ));
                    valid = false;
                }
            }
        }

        // Pauper Commander: all non-commander cards must have a COMMON printing
        let none = Vec::new();
        if kind == CommanderKind::PauperCommander {
            for card in cards {
                if card.rarity == "COMMON" || card.rarity == "LAND" {
                    continue;
                }
                let legal =
                    printings_of.get(&card.name).unwrap_or(&none).iter().any(|(_, r)| r == "COMMON" || r == "LAND");
                if !legal {
                    errors.push(Error::new(
                        "OTHER",
                        &card.name,
                        format!("Invalid rarity: {}", rarity_text(&card.rarity)),
                        true,
                    ));
                    valid = false;
                }
            }
        }

        // Set legality check
        let set_allowed = |code: &str| format.set_codes.is_empty() || format.set_codes.iter().any(|c| c == code);
        for card in cards.iter().chain(sideboard) {
            if set_allowed(&card.set_code) {
                continue;
            }
            let legal = printings_of.get(&card.name).unwrap_or(&none).iter().any(|(set, _)| set_allowed(set))
                || format.single.contains(&card.name);
            if !legal {
                errors.push(Error::new("WRONG_SET", &card.name, format!("Not allowed Set: {}", card.set_code), true));
                valid = false;
            }
        }

        // Per-companion deck-construction legality check (AbstractCommander.java / Brawl.java)
        if let Some(comp) = companion {
            let starting_deck: Vec<&Card> =
                cards.iter().filter(|c| !c.extra_deck).chain(commanders.iter().copied()).collect();
            let min_deck_size = if format.deck_min > 0 { format.deck_min } else { target_size };
            if let Some(rule) = companion_violation(comp, &starting_deck, min_deck_size) {
                let prefix = if kind == CommanderKind::Brawl {
                    "Brawl companion illegal"
                } else {
                    "Commander companion illegal"
                };
                errors.push(Error::new("PRIMARY", &comp.name, format!("{prefix}: {rule}"), true));
                valid = false;
            }
        }

        self.result(deck_type, format, errors, valid, cards, sideboard)
    }

    /// `Freeform`, `FreeformUnlimited`, `Limited`, and `CanadianHighlander`'s own `validate`
    fn simple(&self, deck_type: &str, format: &Format, simple: Simple, cards: &[Card], sideboard: &[Card]) -> Value {
        let mut errors: Vec<Error> = Vec::new();
        let mut valid = true;
        if simple != Simple::FreeformUnlimited {
            let min_size =
                if simple == Simple::CanadianHighlander { format.deck_min.max(100) } else { format.deck_min };
            let maindeck = cards.iter().filter(|c| !c.extra_deck).count();
            if maindeck < min_size {
                errors.push(Error::new(
                    "DECK_SIZE",
                    "Deck",
                    format!("Must contain at least {min_size} cards: has only {maindeck} cards"),
                    false,
                ));
                valid = false;
            }
        }
        if simple == Simple::CanadianHighlander {
            if !sideboard.is_empty() {
                errors.push(Error::new(
                    "DECK_SIZE",
                    "Sideboard",
                    format!("Canadian Highlander does not use a sideboard: has {} cards", sideboard.len()),
                    false,
                ));
                valid = false;
            }
            let mut counts: Vec<(&str, usize)> = Vec::new();
            let mut index: HashMap<&str, usize> = HashMap::new();
            for card in cards {
                match index.get(card.name.as_str()) {
                    Some(&i) => counts[i].1 += 1,
                    None => {
                        index.insert(&card.name, counts.len());
                        counts.push((&card.name, 1));
                    }
                }
            }
            for (name, n) in &counts {
                let max = MAX_COPIES.iter().find(|(card, _)| card == name).map(|(_, m)| *m).unwrap_or(1);
                if *n > max {
                    errors.push(Error::new("OTHER", name, format!("Too many: {n}"), true));
                    valid = false;
                }
            }
            for banned in &format.banned {
                if index.contains_key(banned.as_str()) {
                    errors.push(Error::new("BANNED", banned, "Banned".into(), true));
                    valid = false;
                }
            }
        }
        if simple == Simple::Limited {
            // `countCards(deck.getCards())`: the main deck; no limit but `maxCopiesMap`'s
            let mut counts: Vec<(&str, usize)> = Vec::new();
            for card in cards {
                match counts.iter_mut().find(|(name, _)| *name == card.name) {
                    Some(entry) => entry.1 += 1,
                    None => counts.push((&card.name, 1)),
                }
            }
            for (name, n) in counts {
                if let Some((_, max)) = MAX_COPIES.iter().find(|(card, _)| *card == name) {
                    if n > *max {
                        errors.push(Error::new("OTHER", name, format!("Too many: {n}"), true));
                        valid = false;
                    }
                }
            }
        }
        self.result(deck_type, format, errors, valid, cards, sideboard)
    }

    /// `DeckValidationResult`: the errors sorted (`getErrorsListSorted`), and the Commander brackets of every deck
    fn result(
        &self,
        deck_type: &str,
        format: &Format,
        mut errors: Vec<Error>,
        valid: bool,
        cards: &[Card],
        sideboard: &[Card],
    ) -> Value {
        let partly_valid = errors.iter().all(|e| error_type(&e.kind).1);
        // a stable sort, as List.sort: by type, then group, then message
        errors.sort_by(|a, b| {
            error_type(&a.kind)
                .0
                .cmp(&error_type(&b.kind).0)
                .then_with(|| java_cmp(&a.group, &b.group))
                .then_with(|| java_cmp(&a.message, &b.message))
        });
        json!({
            "deckType": deck_type,
            "name": format.title,
            "shortName": format.short_name,
            "valid": valid,
            "partlyValid": partly_valid,
            "errors": errors.iter().map(Error::to_json).collect::<Vec<_>>(),
            "edhPowerLevel": 0,
            "edhPowerCards": [],
            "edhPowerDetails": [],
            "commanderBrackets": self.brackets(cards, sideboard),
        })
    }

    /// `CommanderBrackets.analyze`, then a `BracketInfo` per level 1..5
    fn brackets(&self, cards: &[Card], sideboard: &[Card]) -> Value {
        let all: Vec<&Card> = cards.iter().chain(sideboard).collect();
        let sorted = |mut names: Vec<String>| {
            names.sort_by(|a, b| java_cmp(a, b));
            names
        };
        let names: HashSet<&str> = all.iter().map(|c| c.name.as_str()).collect();
        let mut in_combo: HashSet<&str> = HashSet::new();
        for (a, b) in &self.combos {
            if names.contains(a.as_str()) && names.contains(b.as_str()) && a != b {
                in_combo.insert(a);
                in_combo.insert(b);
            }
        }
        let mut seen = HashSet::new();
        let combo_cards: Vec<String> = all
            .iter()
            .filter(|c| in_combo.contains(c.name.as_str()) && seen.insert(c.name.as_str()))
            .map(|c| c.name.clone())
            .collect();
        let groups: Vec<(&str, Vec<String>)> = vec![
            (
                GAME_CHANGERS,
                sorted(all.iter().filter(|c| self.game_changers.contains(&c.name)).map(|c| c.name.clone()).collect()),
            ),
            (
                FAST_MANA_GAME_CHANGERS,
                sorted(
                    all.iter()
                        .filter(|c| self.fast_mana_game_changers.contains(&c.name))
                        .map(|c| c.name.clone())
                        .collect(),
                ),
            ),
            (INFINITE_COMBOS, sorted(combo_cards)),
            (
                MASS_LAND_DESTRUCTION,
                sorted(all.iter().filter(|c| c.mass_land_destruction).map(|c| c.name.clone()).collect()),
            ),
            (EXTRA_TURNS, sorted(all.iter().filter(|c| c.extra_turn).map(|c| c.name.clone()).collect())),
        ];
        let max = |group: &str, level: usize| {
            GROUP_LIMITS.iter().find(|(g, _)| *g == group).map(|(_, limits)| limits[level.min(MAX_LEVEL)]).unwrap_or(0)
        };
        (1..=MAX_LEVEL)
            .map(|level| {
                let mut bad: Vec<String> = Vec::new();
                for (group, cards) in &groups {
                    if cards.len() > max(group, level) {
                        bad.extend(cards.iter().cloned());
                    }
                }
                let mut bad = sorted(bad);
                bad.dedup();
                json!({
                    "level": level,
                    "name": format!("Bracket {level}"),
                    "shortName": format!("B{level}"),
                    "valid": bad.is_empty(),
                    "badCards": bad,
                    "groups": groups.iter().map(|(group, cards)| json!({
                        "name": group,
                        "count": cards.len(),
                        "max": max(group, level),
                        "cards": cards,
                    })).collect::<Vec<_>>(),
                })
            })
            .collect()
    }
}

struct Error {
    kind: String,
    group: String,
    message: String,
    card_name: Option<String>,
}

impl Error {
    fn new(kind: &str, group: &str, message: String, card_error: bool) -> Error {
        Error { kind: kind.into(), group: group.into(), message, card_name: card_error.then(|| group.to_string()) }
    }

    fn to_json(&self) -> Value {
        let mut error = json!({"type": self.kind, "group": self.group, "message": self.message});
        if let Some(card) = &self.card_name {
            error["cardName"] = Value::String(card.clone());
        }
        error
    }
}

/// `String.compareTo`: by UTF-16 code unit
pub fn java_cmp(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

fn card_types(card: &Card) -> Vec<String> {
    let mut out: Vec<String> =
        card.types.split([',', ' ']).map(|s| s.trim().to_ascii_uppercase()).filter(|s| !s.is_empty()).collect();
    if out.is_empty() {
        if card.commander_flags & cmd_flags::CREATURE != 0 {
            out.push("CREATURE".into());
        }
        if card.commander_flags & cmd_flags::PLANESWALKER != 0 {
            out.push("PLANESWALKER".into());
        }
        if card.commander_flags & cmd_flags::BACKGROUND != 0 {
            out.push("ENCHANTMENT".into());
        }
        if card.commander_flags & cmd_flags::VEHICLE != 0 {
            out.push("ARTIFACT".into());
        }
        if out.is_empty() && card.rarity.eq_ignore_ascii_case("LAND") {
            out.push("LAND".into());
        }
    }
    out.sort();
    out.dedup();
    out
}

fn is_land_card(card: &Card) -> bool {
    card_types(card).iter().any(|t| t == "LAND")
}

fn is_creature_card(card: &Card) -> bool {
    card_types(card).iter().any(|t| t == "CREATURE")
}

fn is_permanent_card(card: &Card) -> bool {
    card_types(card)
        .iter()
        .any(|t| matches!(t.as_str(), "ARTIFACT" | "BATTLE" | "CREATURE" | "ENCHANTMENT" | "LAND" | "PLANESWALKER"))
}

fn has_kaheera_subtype(card: &Card) -> bool {
    card.subtypes.split([',', ' ']).any(|s| {
        matches!(s.trim().to_ascii_uppercase().as_str(), "CAT" | "ELEMENTAL" | "NIGHTMARE" | "DINOSAUR" | "BEAST")
    })
}

/// Checks per-companion deck-construction restrictions (`CompanionCondition.isLegal`) against the starting deck
/// (maindeck + commanders, excluding the companion itself). Returns `Some(rule)` when violated, `None` when legal.
fn companion_violation(companion: &Card, starting_deck: &[&Card], min_deck_size: usize) -> Option<&'static str> {
    match companion.name.as_str() {
        "Gyruda, Doom of Depths" => {
            let ok = starting_deck.iter().copied().all(|c| c.mana_value.unsigned_abs().is_multiple_of(2));
            (!ok).then_some("Your starting deck contains only cards with even mana values.")
        }
        "Obosh, the Preypiercer" => {
            let ok = starting_deck
                .iter()
                .copied()
                .all(|c| is_land_card(c) || !c.mana_value.unsigned_abs().is_multiple_of(2));
            (!ok).then_some("Your starting deck contains only cards with odd mana values and land cards.")
        }
        "Keruga, the Macrosage" => {
            let ok = starting_deck.iter().copied().all(|c| is_land_card(c) || c.mana_value >= 3);
            (!ok).then_some("Your starting deck contains only cards with mana value 3 or greater and land cards.")
        }
        "Lurrus of the Dream-Den" => {
            let ok = starting_deck.iter().copied().filter(|c| is_permanent_card(c)).all(|c| c.mana_value <= 2);
            (!ok).then_some("Each permanent card in your starting deck has mana value 2 or less.")
        }
        "Lutri, the Spellchaser" => {
            let mut seen = HashSet::new();
            let ok = starting_deck.iter().copied().filter(|c| !is_land_card(c)).all(|c| seen.insert(c.name.as_str()));
            (!ok).then_some("Each nonland card in your starting deck has a different name.")
        }
        "Umori, the Collector" => {
            let mut shared: Option<HashSet<String>> = None;
            let mut ok = true;
            for card in starting_deck.iter().copied().filter(|c| !is_land_card(c)) {
                let types: HashSet<String> = card_types(card).into_iter().collect();
                match &mut shared {
                    None => {
                        if types.is_empty() {
                            ok = false;
                            break;
                        }
                        shared = Some(types);
                    }
                    Some(acc) => {
                        acc.retain(|t| types.contains(t));
                        if acc.is_empty() {
                            ok = false;
                            break;
                        }
                    }
                }
            }
            (!ok).then_some("Each nonland card in your starting deck shares a card type.")
        }
        "Yorion, Sky Nomad" => {
            let ok = starting_deck.len() >= min_deck_size + 20;
            (!ok).then_some("Your starting deck contains at least twenty cards more than the minimum deck size.")
        }
        "Kaheera, the Orphanguard" => {
            let ok = starting_deck
                .iter()
                .copied()
                .filter(|c| is_creature_card(c))
                .all(|c| c.changeling || has_kaheera_subtype(c));
            (!ok).then_some(
                "Each creature card in your starting deck is a Cat, Elemental, Nightmare, Dinosaur, or Beast card.",
            )
        }
        "Jegantha, the Wellspring" => {
            let ok = starting_deck.iter().copied().all(|c| {
                let mut seen = HashSet::new();
                c.mana_cost_symbols.iter().all(|sym| seen.insert(sym.as_str()))
            });
            (!ok).then_some("No card in your starting deck has more than one of the same mana symbol in its mana cost.")
        }
        "Zirda, the Dawnwaker" => {
            let ok = starting_deck.iter().copied().filter(|c| is_permanent_card(c)).all(|c| c.has_activated_ability);
            (!ok).then_some("Each permanent card in your starting deck has an activated ability.")
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(name: &str, set: &str, rarity: &str) -> Card {
        Card {
            name: name.into(),
            set_code: set.into(),
            rarity: rarity.into(),
            extra_deck: false,
            mass_land_destruction: false,
            extra_turn: false,
            identity: 0,
            commander_flags: 0,
            mana_value: 0,
            types: String::new(),
            subtypes: String::new(),
            changeling: false,
            mana_cost_symbols: Vec::new(),
            has_activated_ability: false,
        }
    }

    fn pauper() -> Format {
        Format {
            plain: true,
            simple: None,
            commander: None,
            title: "Constructed - Pauper".into(),
            short_name: "Pauper".into(),
            deck_min: 60,
            set_codes: vec![],
            banned: vec!["Gush".into()],
            restricted: vec![],
            single: HashSet::new(),
            rarities: vec!["COMMON".into()],
            banned_commander: vec![],
            banned_partner: vec![],
            banned_companion: vec![],
        }
    }

    #[test]
    fn counts_rarities_and_sorts_errors() {
        let formats = Formats {
            formats: HashMap::new(),
            game_changers: HashSet::new(),
            fast_mana_game_changers: HashSet::new(),
            combos: vec![],
        };
        let mut cards: Vec<Card> = (0..5).map(|_| card("Lightning Bolt", "M10", "COMMON")).collect();
        cards.push(card("Gush", "MMQ", "COMMON"));
        cards.push(card("Baneslayer Angel", "M10", "MYTHIC"));
        let printings =
            HashMap::from([("Baneslayer Angel".to_string(), vec![("M10".to_string(), "MYTHIC".to_string())])]);
        let result = formats.validate("Constructed - Pauper", &pauper(), &cards, &[], &printings).unwrap();
        assert_eq!(result["valid"], false);
        assert_eq!(result["partlyValid"], false);
        let messages: Vec<&str> =
            result["errors"].as_array().unwrap().iter().map(|e| e["message"].as_str().unwrap()).collect();
        assert_eq!(
            messages,
            vec!["Must contain at least 60 cards: has only 7 cards", "Banned", "Invalid rarity: Mythic", "Too many: 5"]
        );
        assert!(result["errors"][0].get("cardName").is_none());
        assert_eq!(result["errors"][1]["cardName"], "Gush");
        assert_eq!(result["commanderBrackets"].as_array().unwrap().len(), 5);
    }

    #[test]
    fn utf16_order() {
        assert_eq!(java_cmp("Ab", "a"), Ordering::Less);
        assert_eq!(java_cmp("\u{FF5E}", "\u{1F600}"), Ordering::Greater);
    }

    fn simple_format(name: &str, deck_min: usize) -> Format {
        Format {
            plain: false,
            simple: Simple::of(name),
            commander: None,
            title: name.into(),
            short_name: String::new(),
            deck_min,
            set_codes: vec![],
            banned: vec![],
            restricted: vec![],
            single: HashSet::new(),
            rarities: vec![],
            banned_commander: vec![],
            banned_partner: vec![],
            banned_companion: vec![],
        }
    }

    #[test]
    fn freeform_and_limited_validate_as_their_java_classes() {
        let formats = Formats {
            formats: HashMap::new(),
            game_changers: HashSet::new(),
            fast_mana_game_changers: HashSet::new(),
            combos: vec![],
        };
        let printings = HashMap::new();
        // Freeform: 39 cards is short; any number of copies and any sideboard is fine
        let freeform = simple_format("Constructed - Freeform", 40);
        let mut cards: Vec<Card> = (0..39).map(|_| card("Black Lotus", "LEA", "RARE")).collect();
        let sideboard: Vec<Card> = (0..20).map(|_| card("Mox Ruby", "LEA", "RARE")).collect();
        let result = formats.validate("Constructed - Freeform", &freeform, &cards, &sideboard, &printings).unwrap();
        assert_eq!(result["valid"], json!(false));
        assert_eq!(result["partlyValid"], json!(true));
        assert_eq!(result["errors"].as_array().unwrap().len(), 1);
        assert_eq!(result["errors"][0]["message"], json!("Must contain at least 40 cards: has only 39 cards"));
        assert_eq!(result["commanderBrackets"].as_array().unwrap().len(), 5);
        cards.push(card("Black Lotus", "LEA", "RARE"));
        assert_eq!(
            formats.validate("Constructed - Freeform", &freeform, &cards, &sideboard, &printings).unwrap()["valid"],
            json!(true)
        );
        // Freeform Unlimited: anything
        let unlimited = simple_format("Constructed - Freeform Unlimited", 0);
        let one = vec![card("Island", "M10", "LAND")];
        let result = formats.validate("Constructed - Freeform Unlimited", &unlimited, &one, &[], &printings).unwrap();
        assert_eq!(result["valid"], json!(true));
        assert_eq!(result["errors"], json!([]));
        // Limited: a pool's copies are fine, but a card's own limit holds
        let limited = simple_format("Limited", 40);
        let mut pool: Vec<Card> = (0..32).map(|_| card("Grizzly Bears", "M10", "COMMON")).collect();
        pool.extend((0..8).map(|_| card("Seven Dwarves", "ELD", "COMMON")));
        let result = formats.validate("Limited", &limited, &pool, &[], &printings).unwrap();
        assert_eq!(result["valid"], json!(false));
        assert_eq!(result["partlyValid"], json!(false));
        assert_eq!(result["errors"][0]["group"], json!("Seven Dwarves"));
        assert_eq!(result["errors"][0]["message"], json!("Too many: 8"));
        pool.pop();
        pool.push(card("Grizzly Bears", "M10", "COMMON"));
        assert_eq!(formats.validate("Limited", &limited, &pool, &[], &printings).unwrap()["valid"], json!(true));
    }

    #[test]
    fn commander_and_brawl_validate_color_identity_singleton_and_bans() {
        let formats = Formats {
            formats: HashMap::new(),
            game_changers: HashSet::new(),
            fast_mana_game_changers: HashSet::new(),
            combos: vec![],
        };
        let printings = HashMap::new();
        let commander_fmt = Format {
            plain: false,
            simple: None,
            commander: CommanderKind::of("Variant Magic - Commander"),
            title: "Commander".into(),
            short_name: "EDH".into(),
            deck_min: 98,
            set_codes: vec![],
            banned: vec!["Black Lotus".into()],
            restricted: vec![],
            single: HashSet::new(),
            rarities: vec![],
            banned_commander: vec![],
            banned_partner: vec![],
            banned_companion: vec![],
        };
        let mut cmdr = card("Atraxa, Praetors' Voice", "C16", "MYTHIC");
        cmdr.identity = 1 | 2 | 4 | 16; // WUBG
        cmdr.commander_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE;
        let mut cards: Vec<Card> = (0..98)
            .map(|_| {
                let mut p = card("Plains", "M10", "LAND");
                p.identity = 1;
                p
            })
            .collect();
        let mut sol = card("Sol Ring", "C16", "UNCOMMON");
        sol.identity = 0;
        cards.push(sol);
        let ok =
            formats.validate("Variant Magic - Commander", &commander_fmt, &cards, &[cmdr.clone()], &printings).unwrap();
        assert_eq!(ok["valid"], json!(true));

        // Off-color Red card fails color identity
        let mut bolt = card("Lightning Bolt", "M10", "COMMON");
        bolt.identity = 8; // R
        cards[0] = bolt;
        let bad_id =
            formats.validate("Variant Magic - Commander", &commander_fmt, &cards, &[cmdr.clone()], &printings).unwrap();
        assert_eq!(bad_id["valid"], json!(false));
        assert!(bad_id["errors"][0]["message"].as_str().unwrap().contains("Invalid color identity (includes {R}"));

        // Brawl: 59 + 1 planeswalker commander = 60 valid
        let brawl_fmt = Format {
            plain: false,
            simple: None,
            commander: CommanderKind::of("Variant Magic - Brawl"),
            title: "Brawl".into(),
            short_name: "Brawl".into(),
            deck_min: 60,
            set_codes: vec![],
            banned: vec![],
            restricted: vec![],
            single: HashSet::new(),
            rarities: vec![],
            banned_commander: vec![],
            banned_partner: vec![],
            banned_companion: vec![],
        };
        let mut pw = card("Teferi, Hero of Dominaria", "DOM", "MYTHIC");
        pw.identity = 1 | 2;
        pw.commander_flags = cmd_flags::LEGENDARY | cmd_flags::PLANESWALKER;
        let brawl_cards: Vec<Card> = (0..59)
            .map(|_| {
                let mut c = card("Island", "DOM", "LAND");
                c.identity = 2;
                c
            })
            .collect();
        let brawl_ok = formats.validate("Variant Magic - Brawl", &brawl_fmt, &brawl_cards, &[pw], &printings).unwrap();
        assert_eq!(brawl_ok["valid"], json!(true));
    }

    #[test]
    fn exotic_formats_and_commander_predicates_validate_without_declining() {
        let formats = Formats {
            formats: HashMap::new(),
            game_changers: HashSet::new(),
            fast_mana_game_changers: HashSet::new(),
            combos: vec![],
        };
        let printings = HashMap::new();
        let mk_fmt = |name: &str| Format {
            plain: false,
            simple: Simple::of(name),
            commander: CommanderKind::of(name),
            title: name.into(),
            short_name: name.into(),
            deck_min: 0,
            set_codes: vec![],
            banned: vec![],
            restricted: vec![],
            single: HashSet::new(),
            rarities: vec![],
            banned_commander: vec![],
            banned_partner: vec![],
            banned_companion: vec!["Lutri, the Spellchaser".into()],
        };

        // Oathbreaker: 58 main + 1 PW + 1 Instant = 60 valid
        let ob = mk_fmt("Variant Magic - Oathbreaker");
        let mut pw = card("Chandra, Torch of Defiance", "KLD", "MYTHIC");
        pw.identity = 8;
        pw.commander_flags = cmd_flags::PLANESWALKER;
        pw.types = "PLANESWALKER".into();
        let mut sig = card("Lightning Bolt", "M10", "COMMON");
        sig.identity = 8;
        sig.types = "INSTANT".into();
        let ob_main: Vec<Card> = (0..58)
            .map(|_| {
                let mut m = card("Mountain", "M10", "LAND");
                m.identity = 8;
                m
            })
            .collect();
        assert_eq!(
            formats.validate("Variant Magic - Oathbreaker", &ob, &ob_main, &[pw, sig], &printings).unwrap()["valid"],
            json!(true)
        );

        // Tiny Leaders: 49 main + 1 commander = 50 valid, MV > 3 fails
        let tl = mk_fmt("Variant Magic - Tiny Leaders");
        let mut tl_cmdr = card("Geist of Saint Traft", "ISD", "MYTHIC");
        tl_cmdr.identity = 1 | 2;
        tl_cmdr.commander_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE;
        tl_cmdr.mana_value = 3;
        let mut tl_main: Vec<Card> = (0..49)
            .map(|_| {
                let mut p = card("Plains", "M10", "LAND");
                p.identity = 1;
                p
            })
            .collect();
        assert_eq!(
            formats.validate("Variant Magic - Tiny Leaders", &tl, &tl_main, &[tl_cmdr.clone()], &printings).unwrap()
                ["valid"],
            json!(true)
        );
        tl_main[0] = Card { mana_value: 4, identity: 1, ..card("Wrath of God", "M10", "RARE") };
        assert_eq!(
            formats.validate("Variant Magic - Tiny Leaders", &tl, &tl_main, &[tl_cmdr], &printings).unwrap()["valid"],
            json!(false)
        );

        // Canadian Highlander: 100 singleton valid, duplicate non-basic invalid
        let ch = mk_fmt("Variant Magic - Canadian Highlander");
        let mut ch_main: Vec<Card> = (0..100).map(|_| card("Forest", "M10", "LAND")).collect();
        assert_eq!(
            formats.validate("Variant Magic - Canadian Highlander", &ch, &ch_main, &[], &printings).unwrap()["valid"],
            json!(true)
        );
        ch_main[0] = card("Sol Ring", "C16", "UNCOMMON");
        ch_main[1] = card("Sol Ring", "C16", "UNCOMMON");
        assert_eq!(
            formats.validate("Variant Magic - Canadian Highlander", &ch, &ch_main, &[], &printings).unwrap()["valid"],
            json!(false)
        );

        // Freeform Unlimited Commander: any size with 1 commander is valid
        let fuc = mk_fmt("Variant Magic - Freeform Unlimited Commander");
        assert_eq!(
            formats
                .validate(
                    "Variant Magic - Freeform Unlimited Commander",
                    &fuc,
                    &[card("Mountain", "M10", "LAND")],
                    &[card("Grizzly Bears", "M10", "COMMON")],
                    &printings,
                )
                .unwrap()["valid"],
            json!(true)
        );

        // Pauper Commander: uncommon creature + 99 commons valid; rare in main invalid
        let pdh = mk_fmt("Variant Magic - Pauper Commander");
        let mut pdh_cmdr = card("Syr Konrad, the Grim", "ELD", "UNCOMMON");
        pdh_cmdr.identity = 4;
        pdh_cmdr.commander_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE;
        let mut pdh_main: Vec<Card> = (0..99)
            .map(|_| {
                let mut s = card("Swamp", "M10", "LAND");
                s.identity = 4;
                s
            })
            .collect();
        assert_eq!(
            formats
                .validate("Variant Magic - Pauper Commander", &pdh, &pdh_main, &[pdh_cmdr.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        pdh_main[0] = Card { identity: 4, ..card("Damnation", "PLC", "RARE") };
        assert_eq!(
            formats.validate("Variant Magic - Pauper Commander", &pdh, &pdh_main, &[pdh_cmdr], &printings).unwrap()
                ["valid"],
            json!(false)
        );

        // Partner With + Companion in Commander validates instead of returning None
        let cmd = mk_fmt("Variant Magic - Commander");
        let mut p1 = card("Pir, Imaginative Rascal", "BBD", "RARE");
        p1.identity = 16;
        p1.mana_value = 3;
        p1.commander_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE | cmd_flags::PARTNER_WITH;
        let mut p2 = card("Toothy, Imaginary Friend", "BBD", "RARE");
        p2.identity = 2;
        p2.mana_value = 4;
        p2.commander_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE | cmd_flags::PARTNER_WITH;
        let mut comp = card("Keruga, the Macrosage", "IKO", "RARE");
        comp.identity = 2 | 16;
        comp.mana_value = 5;
        comp.commander_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE | cmd_flags::COMPANION;
        let cmd_main: Vec<Card> = (0..98)
            .map(|_| {
                let mut f = card("Forest", "M10", "LAND");
                f.identity = 16;
                f
            })
            .collect();
        assert_eq!(
            formats.validate("Variant Magic - Commander", &cmd, &cmd_main, &[p1, p2, comp], &printings).unwrap()
                ["valid"],
            json!(true)
        );
    }

    #[test]
    fn companion_deck_construction_rules_enforced_in_commander_and_brawl() {
        let formats = Formats {
            formats: HashMap::new(),
            game_changers: HashSet::new(),
            fast_mana_game_changers: HashSet::new(),
            combos: vec![],
        };
        let printings = HashMap::new();
        let mk_fmt = |name: &str, deck_min: usize| Format {
            plain: false,
            simple: Simple::of(name),
            commander: CommanderKind::of(name),
            title: name.into(),
            short_name: name.into(),
            deck_min,
            set_codes: vec![],
            banned: vec![],
            restricted: vec![],
            single: HashSet::new(),
            rarities: vec![],
            banned_commander: vec![],
            banned_partner: vec![],
            banned_companion: vec![],
        };
        let typed = |name: &str, mv: i32, types: &str, identity: u8, flags: u32| Card {
            mana_value: mv,
            types: types.into(),
            identity,
            commander_flags: flags,
            ..card(name, "IKO", "RARE")
        };
        let lands = |name: &str, identity: u8, count: usize| -> Vec<Card> {
            (0..count).map(|_| typed(name, 0, "LAND", identity, 0)).collect()
        };

        let cmd = mk_fmt("Variant Magic - Commander", 98);
        let brawl = mk_fmt("Variant Magic - Brawl", 60);
        let cmdr_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE;
        let comp_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE | cmd_flags::COMPANION;

        // 1. Gyruda: even mana values only (lands MV 0 allowed; odd MV rejected)
        let gyruda = typed("Gyruda, Doom of Depths", 6, "CREATURE", 2 | 4, comp_flags);
        let even_cmdr = typed("Lazav, Dimir Mastermind", 4, "CREATURE", 2 | 4, cmdr_flags);
        let mut deck = lands("Swamp", 4, 98);
        deck.push(typed("Sign in Blood", 2, "SORCERY", 4, 0));
        assert_eq!(
            formats
                .validate("Variant Magic - Commander", &cmd, &deck, &[even_cmdr.clone(), gyruda.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        deck[0] = typed("Dark Ritual", 1, "INSTANT", 4, 0);
        let res = formats.validate("Variant Magic - Commander", &cmd, &deck, &[even_cmdr, gyruda], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert!(res["errors"][0]["message"].as_str().unwrap().contains("even mana values"));

        // 2. Obosh: odd mana values + lands (MV 0 nonland and MV 2 nonland rejected)
        let obosh = typed("Obosh, the Preypiercer", 5, "CREATURE", 4 | 8, comp_flags);
        let odd_cmdr = typed("Judith, the Scourge Diva", 3, "CREATURE", 4 | 8, cmdr_flags);
        let mut deck = lands("Mountain", 8, 98);
        deck.push(typed("Lightning Bolt", 1, "INSTANT", 8, 0));
        assert_eq!(
            formats
                .validate("Variant Magic - Commander", &cmd, &deck, &[odd_cmdr.clone(), obosh.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        deck[0] = typed("Ornithopter", 0, "ARTIFACT,CREATURE", 0, 0);
        let res = formats.validate("Variant Magic - Commander", &cmd, &deck, &[odd_cmdr, obosh], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert!(res["errors"][0]["message"].as_str().unwrap().contains("odd mana values"));

        // 3. Keruga: MV >= 3 + lands (MV 2 commander rejected)
        let keruga = typed("Keruga, the Macrosage", 5, "CREATURE", 2 | 16, comp_flags);
        let big_cmdr = typed("Tatyova, Benthic Druid", 5, "CREATURE", 2 | 16, cmdr_flags);
        let mut deck = lands("Forest", 16, 98);
        deck.push(typed("Cultivate", 3, "SORCERY", 16, 0));
        assert_eq!(
            formats
                .validate("Variant Magic - Commander", &cmd, &deck, &[big_cmdr, keruga.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        let small_cmdr = typed("Kinnan, Bonder Prodigy", 2, "CREATURE", 2 | 16, cmdr_flags);
        let res =
            formats.validate("Variant Magic - Commander", &cmd, &deck, &[small_cmdr, keruga], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert!(res["errors"][0]["message"].as_str().unwrap().contains("mana value 3 or greater"));

        // 4. Lurrus: permanents MV <= 2 (MV 4 sorcery allowed; MV 3 permanent rejected)
        let lurrus = typed("Lurrus of the Dream-Den", 3, "CREATURE", 1 | 4, comp_flags);
        let cheap_cmdr = typed("Ayli, Eternal Pilgrim", 2, "CREATURE", 1 | 4, cmdr_flags);
        let mut deck = lands("Plains", 1, 97);
        deck.push(typed("Wrath of God", 4, "SORCERY", 1, 0));
        deck.push(typed("Sol Ring", 1, "ARTIFACT", 0, 0));
        assert_eq!(
            formats
                .validate("Variant Magic - Commander", &cmd, &deck, &[cheap_cmdr.clone(), lurrus.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        deck[0] = typed("Phyrexian Arena", 3, "ENCHANTMENT", 4, 0);
        let res =
            formats.validate("Variant Magic - Commander", &cmd, &deck, &[cheap_cmdr, lurrus], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert!(res["errors"][0]["message"].as_str().unwrap().contains("mana value 2 or less"));

        // 5. Lutri: each nonland has a different name (duplicate Relentless Rats rejected even though MAX_COPIES allows it)
        let lutri = typed("Lutri, the Spellchaser", 3, "CREATURE", 2 | 8, comp_flags);
        let freeform_cmd = mk_fmt("Variant Magic - Freeform Commander", 98);
        let ur_cmdr = typed("Niv-Mizzet, Parun", 6, "CREATURE", 2 | 4 | 8, cmdr_flags);
        let mut deck = lands("Swamp", 4, 97);
        deck.push(typed("Relentless Rats", 3, "CREATURE", 4, 0));
        deck.push(typed("Dark Ritual", 1, "INSTANT", 4, 0));
        assert_eq!(
            formats
                .validate(
                    "Variant Magic - Freeform Commander",
                    &freeform_cmd,
                    &deck,
                    &[ur_cmdr.clone(), lutri.clone()],
                    &printings,
                )
                .unwrap()["valid"],
            json!(true)
        );
        deck[98] = typed("Relentless Rats", 3, "CREATURE", 4, 0);
        let res = formats
            .validate("Variant Magic - Freeform Commander", &freeform_cmd, &deck, &[ur_cmdr, lutri], &printings)
            .unwrap();
        assert_eq!(res["valid"], json!(false));
        assert!(res["errors"][0]["message"].as_str().unwrap().contains("different name"));

        // 6. Umori: each nonland shares a card type (CREATURE + ARTIFACT,CREATURE ok; adding INSTANT fails)
        let umori = typed("Umori, the Collector", 4, "CREATURE", 4 | 16, comp_flags);
        let bg_cmdr = typed("Meren of Clan Nel Toth", 4, "CREATURE", 4 | 16, cmdr_flags);
        let mut deck = lands("Forest", 16, 97);
        deck.push(typed("Solemn Simulacrum", 4, "ARTIFACT,CREATURE", 0, 0));
        deck.push(typed("Llanowar Elves", 1, "CREATURE", 16, 0));
        assert_eq!(
            formats
                .validate("Variant Magic - Commander", &cmd, &deck, &[bg_cmdr.clone(), umori.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        deck[0] = typed("Dark Ritual", 1, "INSTANT", 4, 0);
        let res = formats.validate("Variant Magic - Commander", &cmd, &deck, &[bg_cmdr, umori], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert!(res["errors"][0]["message"].as_str().unwrap().contains("shares a card type"));

        // 7. Yorion: needs >= min_deck_size + 20 cards, so rejected in 100-card Commander and 60-card Brawl
        let yorion = typed("Yorion, Sky Nomad", 5, "CREATURE", 1 | 2, comp_flags);
        let wu_cmdr = typed("Brago, King Eternal", 4, "CREATURE", 1 | 2, cmdr_flags);
        let cmd_deck = lands("Island", 2, 99);
        let res = formats
            .validate("Variant Magic - Commander", &cmd, &cmd_deck, &[wu_cmdr.clone(), yorion.clone()], &printings)
            .unwrap();
        assert_eq!(res["valid"], json!(false));
        assert_eq!(
            res["errors"][0]["message"],
            json!("Commander companion illegal: Your starting deck contains at least twenty cards more than the minimum deck size.")
        );
        let brawl_deck = lands("Island", 2, 59);
        let res =
            formats.validate("Variant Magic - Brawl", &brawl, &brawl_deck, &[wu_cmdr, yorion], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert_eq!(
            res["errors"][0]["message"],
            json!("Brawl companion illegal: Your starting deck contains at least twenty cards more than the minimum deck size.")
        );

        // 8. Kaheera: each creature is Cat/Elemental/Nightmare/Dinosaur/Beast (or Changeling); noncreatures allowed
        let kaheera = typed("Kaheera, the Orphanguard", 3, "CREATURE", 1 | 16, comp_flags);
        let mut cat_cmdr = typed("Arahbo, Roar of the World", 5, "CREATURE", 1 | 16, cmdr_flags);
        cat_cmdr.subtypes = "Cat,Avatar".into();
        let mut deck = lands("Forest", 16, 96);
        let mut beast = typed("Questing Beast", 4, "CREATURE", 16, 0);
        beast.subtypes = "Beast".into();
        let mut changeling = typed("Universal Automaton", 1, "ARTIFACT,CREATURE", 0, 0);
        changeling.subtypes = "Shapeshifter".into();
        changeling.changeling = true;
        deck.push(beast);
        deck.push(changeling);
        deck.push(typed("Swords to Plowshares", 1, "INSTANT", 1, 0));
        assert_eq!(
            formats
                .validate("Variant Magic - Commander", &cmd, &deck, &[cat_cmdr.clone(), kaheera.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        let mut elf = typed("Llanowar Elves", 1, "CREATURE", 16, 0);
        elf.subtypes = "Elf,Druid".into();
        deck[96] = elf;
        let res = formats.validate("Variant Magic - Commander", &cmd, &deck, &[cat_cmdr, kaheera], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert_eq!(
            res["errors"][0]["message"],
            json!(
                "Commander companion illegal: Each creature card in your starting deck is a Cat, Elemental, Nightmare, Dinosaur, or Beast card."
            )
        );

        // 9. Jegantha: no duplicate mana symbol in any card's mana cost (distinct hybrid + mono ok; {W}{W} or split {1}+{1} fails)
        let jegantha = typed("Jegantha, the Wellspring", 5, "CREATURE", 1 | 2 | 4 | 8 | 16, comp_flags);
        let mut wubrg_cmdr = typed("Niv-Mizzet Reborn", 5, "CREATURE", 1 | 2 | 4 | 8 | 16, cmdr_flags);
        wubrg_cmdr.mana_cost_symbols = vec!["{W}".into(), "{U}".into(), "{B}".into(), "{R}".into(), "{G}".into()];
        let mut deck = lands("Plains", 1, 98);
        let mut hybrid = typed("Boros Reckoner", 2, "CREATURE", 1 | 8, 0);
        hybrid.mana_cost_symbols = vec!["{1}".into(), "{R/W}".into(), "{R}".into()];
        deck.push(hybrid);
        assert_eq!(
            formats
                .validate(
                    "Variant Magic - Commander",
                    &cmd,
                    &deck,
                    &[wubrg_cmdr.clone(), jegantha.clone()],
                    &printings,
                )
                .unwrap()["valid"],
            json!(true)
        );
        let mut wrath = typed("Wrath of God", 4, "SORCERY", 1, 0);
        wrath.mana_cost_symbols = vec!["{2}".into(), "{W}".into(), "{W}".into()];
        deck[0] = wrath;
        let res = formats
            .validate("Variant Magic - Commander", &cmd, &deck, &[wubrg_cmdr.clone(), jegantha.clone()], &printings)
            .unwrap();
        assert_eq!(res["valid"], json!(false));
        assert_eq!(
            res["errors"][0]["message"],
            json!(
                "Commander companion illegal: No card in your starting deck has more than one of the same mana symbol in its mana cost."
            )
        );
        let mut split = typed("Fire // Ice", 4, "INSTANT", 2 | 8, 0);
        split.mana_cost_symbols = vec!["{1}".into(), "{R}".into(), "{1}".into(), "{U}".into()];
        deck[0] = split;
        let res =
            formats.validate("Variant Magic - Commander", &cmd, &deck, &[wubrg_cmdr, jegantha], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert!(res["errors"][0]["message"].as_str().unwrap().contains("more than one of the same mana symbol"));

        // 10. Zirda: each permanent card has an activated ability (non-permanent sorcery exempt; vanilla permanent fails)
        let zirda = typed("Zirda, the Dawnwaker", 3, "CREATURE", 1 | 8, comp_flags);
        let mut wr_cmdr = typed("Kenrith, the Returned King", 5, "CREATURE", 1 | 8, cmdr_flags);
        wr_cmdr.has_activated_ability = true;
        let mut deck: Vec<Card> = (0..97)
            .map(|_| {
                let mut m = typed("Mountain", 0, "LAND", 8, 0);
                m.subtypes = "Mountain".into();
                m.has_activated_ability = true;
                m
            })
            .collect();
        let mut sol = typed("Sol Ring", 1, "ARTIFACT", 0, 0);
        sol.has_activated_ability = true;
        deck.push(sol);
        deck.push(typed("Wrath of God", 4, "SORCERY", 1, 0));
        assert_eq!(
            formats
                .validate("Variant Magic - Commander", &cmd, &deck, &[wr_cmdr.clone(), zirda.clone()], &printings)
                .unwrap()["valid"],
            json!(true)
        );
        deck[97] = typed("Savannah Lions", 1, "CREATURE", 1, 0);
        let res = formats
            .validate("Variant Magic - Commander", &cmd, &deck, &[wr_cmdr.clone(), zirda.clone()], &printings)
            .unwrap();
        assert_eq!(res["valid"], json!(false));
        assert_eq!(
            res["errors"][0]["message"],
            json!("Commander companion illegal: Each permanent card in your starting deck has an activated ability.")
        );
        let mut brawl_deck: Vec<Card> = (0..58)
            .map(|_| {
                let mut m = typed("Mountain", 0, "LAND", 8, 0);
                m.has_activated_ability = true;
                m
            })
            .collect();
        brawl_deck.push(typed("Savannah Lions", 1, "CREATURE", 1, 0));
        let res =
            formats.validate("Variant Magic - Brawl", &brawl, &brawl_deck, &[wr_cmdr, zirda], &printings).unwrap();
        assert_eq!(res["valid"], json!(false));
        assert_eq!(
            res["errors"][0]["message"],
            json!("Brawl companion illegal: Each permanent card in your starting deck has an activated ability.")
        );
    }

    #[test]
    fn commander_allows_nine_mixed_nazgul_and_rejects_ten() {
        let formats = Formats {
            formats: HashMap::new(),
            game_changers: HashSet::new(),
            fast_mana_game_changers: HashSet::new(),
            combos: vec![],
        };
        let typed = |name: &str, mv: i32, types: &str, identity: u8, flags: u32| Card {
            mana_value: mv,
            types: types.into(),
            identity,
            commander_flags: flags,
            ..card(name, "LTR", "UNCOMMON")
        };
        let printings = HashMap::new();
        let mut cmdr = typed("Sauron, the Dark Lord", 8, "CREATURE", 4, 0);
        cmdr.commander_flags = cmd_flags::LEGENDARY | cmd_flags::CREATURE;
        let cmd = vec![cmdr];
        let mut deck: Vec<Card> = (0..90).map(|_| typed("Swamp", 0, "LAND", 4, 0)).collect();
        for i in 0..9 {
            deck.push(typed(if i % 2 == 0 { "Nazgûl" } else { "Nazgul" }, 3, "CREATURE", 4, 0));
        }
        let format = Format {
            plain: false,
            simple: None,
            commander: CommanderKind::of("Variant Magic - Commander"),
            title: "Variant Magic - Commander".into(),
            short_name: "Commander".into(),
            deck_min: 99,
            set_codes: vec![],
            banned: vec![],
            restricted: vec![],
            single: HashSet::new(),
            rarities: vec![],
            banned_commander: vec![],
            banned_partner: vec![],
            banned_companion: vec![],
        };
        let ok = formats.validate("Variant Magic - Commander", &format, &deck, &cmd, &printings).unwrap();
        assert_eq!(ok["valid"], json!(true), "9 mixed Nazgul/Nazgûl should be legal: {ok}");
        deck[0] = typed("Nazgûl", 3, "CREATURE", 4, 0);
        let bad = formats.validate("Variant Magic - Commander", &format, &deck, &cmd, &printings).unwrap();
        assert_eq!(bad["valid"], json!(false), "10 mixed Nazgul/Nazgûl must be rejected: {bad}");
        assert!(bad["errors"].to_string().contains("Too many: 10"), "expected Too many: 10, got {bad}");
    }
}
