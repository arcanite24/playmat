//! Parses Scryfall bulk JSON and engine `cards.json` into normalized printing records,
//! constructs `CardView` JSON payloads, and compresses views with a raw-deflate preset dictionary.

use crate::enums::{card_type_enum, sub_type_entry, super_type_enum};
use anyhow::{Context, Result};
use flate2::{Compress, Compression, FlushCompress, Status};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::BufReader;
use std::path::Path;
use uuid::Uuid;

pub const WHITE: u8 = 1;
pub const BLUE: u8 = 2;
pub const BLACK: u8 = 4;
pub const RED: u8 = 8;
pub const GREEN: u8 = 16;

/// Bit flags matching `CatalogExport.commanderFlags` and `playmat_platform::validate::cmd_flags`.
#[allow(dead_code)]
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
    pub const INSTANT_OR_SORCERY: u32 = 1 << 14;
    pub const DOCTOR: u32 = 1 << 15;
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct PrintingRecord {
    pub name: String,
    pub display_full_name: String,
    pub set_code: String,
    pub card_number: String,
    pub card_number_int: i32,
    pub rarity: String,
    pub card_types: Vec<String>,
    pub super_types: Vec<String>,
    pub sub_type_enums: Vec<String>,
    pub sub_type_texts: Vec<String>,
    pub mana_value: i32,
    pub colors: u8,
    pub identity: u8,
    pub various_art: bool,
    pub double_faced: bool,
    pub modal_double_faced: bool,
    pub extra_deck: bool,
    pub mass_land_destruction: bool,
    pub extra_turn: bool,
    pub commander_flags: u32,
    pub search_names: String,
    pub search_rules: String,
    pub search_types: String,
    /// Additional lookup query names (flip name, adventure spell name, back face name, split halves).
    pub alt_names: Vec<String>,
    /// Pre-serialized `CardView` JSON bytes (uncompressed UTF-8).
    pub view_json: Vec<u8>,
}

#[derive(Debug, Deserialize)]
struct ScryfallFace {
    #[serde(default)]
    name: String,
    #[serde(default)]
    mana_cost: String,
    #[serde(default)]
    type_line: String,
    #[serde(default)]
    oracle_text: String,
    #[serde(default)]
    colors: Option<Vec<String>>,
    #[serde(default)]
    power: Option<String>,
    #[serde(default)]
    toughness: Option<String>,
    #[serde(default)]
    loyalty: Option<String>,
    #[serde(default)]
    defense: Option<String>,
}

#[derive(Debug, Deserialize)]
struct ScryfallCard {
    #[serde(default)]
    name: String,
    #[serde(default)]
    lang: Option<String>,
    #[serde(default)]
    layout: String,
    #[serde(default)]
    set: String,
    #[serde(default)]
    collector_number: String,
    #[serde(default)]
    rarity: String,
    #[serde(default)]
    cmc: f64,
    #[serde(default)]
    mana_cost: Option<String>,
    #[serde(default)]
    type_line: Option<String>,
    #[serde(default)]
    oracle_text: Option<String>,
    #[serde(default)]
    colors: Option<Vec<String>>,
    #[serde(default)]
    color_identity: Vec<String>,
    #[serde(default)]
    keywords: Vec<String>,
    #[serde(default)]
    power: Option<String>,
    #[serde(default)]
    toughness: Option<String>,
    #[serde(default)]
    loyalty: Option<String>,
    #[serde(default)]
    defense: Option<String>,
    #[serde(default)]
    frame: Option<String>,
    #[serde(default)]
    card_faces: Vec<ScryfallFace>,
}

#[derive(Debug, Deserialize)]
struct EngineAbility {
    #[serde(default)]
    rule: Option<String>,
}

#[derive(Debug, Deserialize)]
struct EngineCard {
    name: String,
    #[serde(default)]
    set: String,
    #[serde(default)]
    cost: String,
    #[serde(default)]
    types: Vec<String>,
    #[serde(default)]
    supertypes: Vec<String>,
    #[serde(default)]
    subtypes: Vec<String>,
    #[serde(default)]
    power: Option<Value>,
    #[serde(default)]
    toughness: Option<Value>,
    #[serde(default)]
    loyalty: Option<Value>,
    #[serde(default)]
    abilities: Vec<EngineAbility>,
}

pub fn load_printings(scryfall_path: Option<&Path>, cards_json_path: Option<&Path>) -> Result<Vec<PrintingRecord>> {
    let mut records = Vec::new();
    let mut seen_names: HashSet<String> = HashSet::new();

    if let Some(path) = scryfall_path {
        let file = File::open(path).with_context(|| format!("opening Scryfall JSON {}", path.display()))?;
        let reader = BufReader::new(file);
        let scryfall: Vec<ScryfallCard> =
            serde_json::from_reader(reader).with_context(|| format!("parsing Scryfall JSON {}", path.display()))?;
        for card in scryfall {
            if let Some(rec) = convert_scryfall_card(card) {
                seen_names.insert(rec.name.to_ascii_lowercase());
                records.push(rec);
            }
        }
    }

    if let Some(path) = cards_json_path {
        let file = File::open(path).with_context(|| format!("opening cards.json {}", path.display()))?;
        let reader = BufReader::new(file);
        let engine_cards: Vec<EngineCard> =
            serde_json::from_reader(reader).with_context(|| format!("parsing cards.json {}", path.display()))?;
        let mut fallback_num: HashMap<String, i32> = HashMap::new();
        for card in engine_cards {
            if seen_names.contains(&card.name.to_ascii_lowercase()) {
                continue;
            }
            let set_code = if card.set.is_empty() { "UNK".to_string() } else { card.set.to_ascii_uppercase() };
            let next_num = fallback_num.entry(set_code.clone()).or_insert(0);
            *next_num += 1;
            let rec = convert_engine_card(card, &set_code, *next_num);
            seen_names.insert(rec.name.to_ascii_lowercase());
            records.push(rec);
        }
    }

    // Mark `various_art` whenever multiple printings of the same card name appear in one set.
    let mut counts_in_set: HashMap<(String, String), usize> = HashMap::new();
    for r in &records {
        *counts_in_set.entry((r.set_code.to_ascii_lowercase(), r.name.to_ascii_lowercase())).or_insert(0) += 1;
    }
    for r in &mut records {
        if counts_in_set.get(&(r.set_code.to_ascii_lowercase(), r.name.to_ascii_lowercase())).copied().unwrap_or(0) > 1
        {
            r.various_art = true;
            if let Ok(mut val) = serde_json::from_slice::<Value>(&r.view_json) {
                if let Some(obj) = val.as_object_mut() {
                    obj.insert("usesVariousArt".to_string(), Value::Bool(true));
                    if let Ok(bytes) = serde_json::to_vec(&val) {
                        r.view_json = bytes;
                    }
                }
            }
        }
    }

    Ok(records)
}

fn convert_scryfall_card(card: ScryfallCard) -> Option<PrintingRecord> {
    if matches!(card.layout.as_str(), "token" | "double_faced_token" | "emblem" | "art_series") {
        return None;
    }
    if let Some(lang) = card.lang.as_deref() {
        if !lang.eq_ignore_ascii_case("en") {
            return None;
        }
    }
    if card.name.is_empty() || card.set.is_empty() {
        return None;
    }

    let set_code = card.set.to_ascii_uppercase();
    let card_number = card.collector_number.clone();
    let card_number_int = parse_card_number_int(&card_number);

    let is_dfc = matches!(card.layout.as_str(), "transform" | "modal_dfc" | "reversible_card");
    let is_mdfc = card.layout == "modal_dfc";
    let is_flip = card.layout == "flip";
    let is_adventure = matches!(card.layout.as_str(), "adventure" | "omen");
    let is_split = matches!(card.layout.as_str(), "split" | "aftermath" | "room");

    let has_two_faces = card.card_faces.len() >= 2;
    let front_face = has_two_faces.then(|| &card.card_faces[0]);
    let back_face = has_two_faces.then(|| &card.card_faces[1]);

    // XMage names DFCs, flip cards, and adventures by their front face; splits keep "A // B".
    let name = if (is_dfc || is_flip || is_adventure) && front_face.is_some() {
        front_face.unwrap().name.clone()
    } else {
        card.name.clone()
    };
    let display_full_name = card.name.clone();

    let front_type_line =
        front_face.map(|f| f.type_line.as_str()).filter(|s| !s.is_empty()).or(card.type_line.as_deref()).unwrap_or("");
    let (super_types, card_types, sub_type_enums, sub_type_texts) = parse_type_line(front_type_line);

    let back_parsed = back_face.map(|f| parse_type_line(&f.type_line));

    let rarity = normalize_rarity(&card.rarity, &name, &super_types, &card_types);
    let colors =
        color_bits(card.colors.as_deref().or_else(|| front_face.and_then(|f| f.colors.as_deref())).unwrap_or(&[]));
    let identity = color_bits(&card.color_identity);

    let front_oracle = front_face
        .map(|f| f.oracle_text.as_str())
        .filter(|s| !s.is_empty())
        .or(card.oracle_text.as_deref())
        .unwrap_or("");
    let front_rules = split_rules(front_oracle);
    let back_rules = back_face.map(|f| split_rules(&f.oracle_text)).unwrap_or_default();

    let mut all_rules = front_rules.clone();
    all_rules.extend(back_rules.iter().cloned());

    let extra_deck = is_extra_deck(&card_types, &sub_type_enums);
    let mut mass_land_destruction = false;
    let mut extra_turn = false;
    for rule in &all_rules {
        let lower = rule.to_ascii_lowercase();
        mass_land_destruction |= is_mass_land_destruction(&lower);
        extra_turn |= lower.contains("extra turn");
    }

    let front_power = front_face.and_then(|f| f.power.as_deref()).or(card.power.as_deref());
    let front_toughness = front_face.and_then(|f| f.toughness.as_deref()).or(card.toughness.as_deref());
    let front_loyalty = front_face.and_then(|f| f.loyalty.as_deref()).or(card.loyalty.as_deref());
    let front_defense = front_face.and_then(|f| f.defense.as_deref()).or(card.defense.as_deref());

    let commander_flags = compute_commander_flags(
        &super_types,
        &card_types,
        &sub_type_enums,
        &card.keywords,
        &all_rules,
        front_power.is_some() && front_toughness.is_some(),
    );

    let mut alt_names = Vec::new();
    if let Some(bf) = back_face {
        if !bf.name.is_empty() && !bf.name.eq_ignore_ascii_case(&name) {
            alt_names.push(bf.name.clone());
        }
    }
    if display_full_name.contains(" // ") {
        if !display_full_name.eq_ignore_ascii_case(&name) {
            alt_names.push(display_full_name.clone());
        }
        for half in display_full_name.split(" // ") {
            if !half.is_empty() && !half.eq_ignore_ascii_case(&name) {
                alt_names.push(half.to_string());
            }
        }
    }

    let mut search_names_parts = vec![display_full_name.clone()];
    if let Some(bf) = back_face {
        if !bf.name.is_empty() {
            search_names_parts.push(bf.name.clone());
        }
    }
    let search_names = search_names_parts.join("@").to_ascii_lowercase();
    let search_rules = all_rules.join("@").to_ascii_lowercase();

    let mut search_type_parts: Vec<String> = Vec::new();
    search_type_parts.extend(super_types.iter().cloned());
    search_type_parts.extend(card_types.iter().cloned());
    search_type_parts.extend(sub_type_texts.iter().cloned());
    if let Some((bs, bc, _, bsub)) = &back_parsed {
        search_type_parts.extend(bs.iter().cloned());
        search_type_parts.extend(bc.iter().cloned());
        search_type_parts.extend(bsub.iter().cloned());
    }
    let search_types = search_type_parts.join(" ").to_ascii_lowercase();

    let mana_cost_left = parse_mana_symbols(
        front_face.map(|f| f.mana_cost.as_str()).filter(|s| !s.is_empty()).or(card.mana_cost.as_deref()).unwrap_or(""),
    );
    let mana_cost_right = back_face.map(|f| parse_mana_symbols(&f.mana_cost)).unwrap_or_default();

    let frame_style = match card.frame.as_deref() {
        Some("1993") | Some("1997") => "RETRO",
        _ => "M15_NORMAL",
    };

    let second_face_view = if is_dfc {
        back_face.map(|bf| {
            let (bs, bc, bse, _) = back_parsed.as_ref().cloned().unwrap_or_default();
            let b_colors = color_bits(bf.colors.as_deref().unwrap_or(&[]));
            build_card_view_object(
                &bf.name,
                &bf.name,
                &set_code,
                &card_number,
                &rarity,
                &bc,
                &bse,
                &bs,
                b_colors,
                identity,
                frame_style,
                &parse_mana_symbols(&bf.mana_cost),
                &[],
                0,
                bf.power.as_deref().unwrap_or(""),
                bf.toughness.as_deref().unwrap_or(""),
                bf.loyalty.as_deref().unwrap_or(""),
                bf.defense.as_deref().unwrap_or(""),
                &back_rules,
                extra_deck,
                true,
                true,
                true,
                false,
                None,
                None,
                None,
            )
        })
    } else {
        None
    };

    let split_info = if is_split || is_adventure {
        if let (Some(ff), Some(bf)) = (front_face, back_face) {
            Some(SplitInfo {
                is_split_card: is_split,
                left_name: ff.name.clone(),
                left_cost: ff.mana_cost.clone(),
                left_rules: front_rules.clone(),
                left_type_line: ff.type_line.clone(),
                right_name: bf.name.clone(),
                right_cost: bf.mana_cost.clone(),
                right_rules: back_rules.clone(),
                right_type_line: bf.type_line.clone(),
                right_spell_type: if is_adventure { Some(capitalize(&card.layout)) } else { None },
            })
        } else {
            None
        }
    } else {
        None
    };

    let alternate_name = back_face.map(|bf| bf.name.as_str()).filter(|s| !s.is_empty());

    let view = build_card_view_object(
        &name,
        &display_full_name,
        &set_code,
        &card_number,
        &rarity,
        &card_types,
        &sub_type_enums,
        &super_types,
        colors,
        identity,
        frame_style,
        &mana_cost_left,
        &mana_cost_right,
        card.cmc.round() as i32,
        front_power.unwrap_or(""),
        front_toughness.unwrap_or(""),
        front_loyalty.unwrap_or(""),
        front_defense.unwrap_or(""),
        &front_rules,
        extra_deck,
        is_dfc,
        is_dfc,
        false,
        is_flip,
        alternate_name,
        second_face_view,
        split_info.as_ref(),
    );

    let view_json = serde_json::to_vec(&view).ok()?;

    Some(PrintingRecord {
        name,
        display_full_name,
        set_code,
        card_number,
        card_number_int,
        rarity,
        card_types,
        super_types,
        sub_type_enums,
        sub_type_texts,
        mana_value: card.cmc.round() as i32,
        colors,
        identity,
        various_art: false,
        double_faced: is_dfc,
        modal_double_faced: is_mdfc,
        extra_deck,
        mass_land_destruction,
        extra_turn,
        commander_flags,
        search_names,
        search_rules,
        search_types,
        alt_names,
        view_json,
    })
}

fn convert_engine_card(card: EngineCard, set_code: &str, number: i32) -> PrintingRecord {
    let card_number = number.to_string();
    let card_types: Vec<String> = card.types.iter().filter_map(|t| card_type_enum(t).map(str::to_string)).collect();
    let super_types: Vec<String> =
        card.supertypes.iter().filter_map(|t| super_type_enum(t).map(str::to_string)).collect();
    let mut sub_type_enums = Vec::new();
    let mut sub_type_texts = Vec::new();
    for s in &card.subtypes {
        if let Some((e, t)) = sub_type_entry(s) {
            sub_type_enums.push(e.to_string());
            sub_type_texts.push(t.to_string());
        } else {
            sub_type_enums.push(s.to_ascii_uppercase().replace([' ', '-'], "_"));
            sub_type_texts.push(s.clone());
        }
    }

    let mana_symbols = parse_mana_symbols(&card.cost);
    let mana_value = mana_value_from_cost(&mana_symbols);
    let colors = colors_from_mana_symbols(&mana_symbols);
    let rules: Vec<String> = card
        .abilities
        .iter()
        .filter_map(|a| a.rule.as_deref())
        .map(strip_html_tags)
        .filter(|s| !s.is_empty())
        .collect();
    let mut identity = colors;
    for r in &rules {
        identity |= colors_from_mana_symbols(&parse_mana_symbols(r));
    }

    let rarity =
        if is_basic_land(&card.name, &super_types, &card_types) { "LAND".to_string() } else { "COMMON".to_string() };
    let extra_deck = is_extra_deck(&card_types, &sub_type_enums);
    let mut mass_land_destruction = false;
    let mut extra_turn = false;
    for rule in &rules {
        let lower = rule.to_ascii_lowercase();
        mass_land_destruction |= is_mass_land_destruction(&lower);
        extra_turn |= lower.contains("extra turn");
    }

    let power = value_to_stat(card.power.as_ref());
    let toughness = value_to_stat(card.toughness.as_ref());
    let loyalty = value_to_stat(card.loyalty.as_ref());

    let commander_flags = compute_commander_flags(
        &super_types,
        &card_types,
        &sub_type_enums,
        &[],
        &rules,
        !power.is_empty() && !toughness.is_empty(),
    );

    let search_names = card.name.to_ascii_lowercase();
    let search_rules = rules.join("@").to_ascii_lowercase();
    let mut st = Vec::new();
    st.extend(super_types.iter().cloned());
    st.extend(card_types.iter().cloned());
    st.extend(sub_type_texts.iter().cloned());
    let search_types = st.join(" ").to_ascii_lowercase();

    let view = build_card_view_object(
        &card.name,
        &card.name,
        set_code,
        &card_number,
        &rarity,
        &card_types,
        &sub_type_enums,
        &super_types,
        colors,
        identity,
        "M15_NORMAL",
        &mana_symbols,
        &[],
        mana_value,
        &power,
        &toughness,
        &loyalty,
        "",
        &rules,
        extra_deck,
        false,
        false,
        false,
        false,
        None,
        None,
        None,
    );
    let view_json = serde_json::to_vec(&view).unwrap_or_else(|_| b"{}".to_vec());

    PrintingRecord {
        name: card.name.clone(),
        display_full_name: card.name,
        set_code: set_code.to_string(),
        card_number,
        card_number_int: number,
        rarity,
        card_types,
        super_types,
        sub_type_enums,
        sub_type_texts,
        mana_value,
        colors,
        identity,
        various_art: false,
        double_faced: false,
        modal_double_faced: false,
        extra_deck,
        mass_land_destruction,
        extra_turn,
        commander_flags,
        search_names,
        search_rules,
        search_types,
        alt_names: Vec::new(),
        view_json,
    }
}

struct SplitInfo {
    is_split_card: bool,
    left_name: String,
    left_cost: String,
    left_rules: Vec<String>,
    left_type_line: String,
    right_name: String,
    right_cost: String,
    right_rules: Vec<String>,
    right_type_line: String,
    right_spell_type: Option<String>,
}

#[allow(clippy::too_many_arguments)]
fn build_card_view_object(
    name: &str,
    display_full_name: &str,
    set_code: &str,
    card_number: &str,
    rarity: &str,
    card_types: &[String],
    sub_types: &[String],
    super_types: &[String],
    colors: u8,
    identity: u8,
    frame_style: &str,
    mana_cost_left: &[String],
    mana_cost_right: &[String],
    mana_value: i32,
    power: &str,
    toughness: &str,
    loyalty: &str,
    defense: &str,
    rules: &[String],
    extra_deck: bool,
    transformable: bool,
    is_double_faced: bool,
    back_face: bool,
    flip_card: bool,
    alternate_name: Option<&str>,
    second_card_face: Option<Value>,
    split: Option<&SplitInfo>,
) -> Value {
    let id = Uuid::new_v4().to_string();
    let color_obj = color_object(colors);
    let mut map = Map::new();
    map.insert("id".to_string(), json!(id));
    map.insert("cardId".to_string(), json!(id));
    map.insert("name".to_string(), json!(name));
    map.insert("displayName".to_string(), json!(name));
    map.insert("displayFullName".to_string(), json!(display_full_name));
    map.insert("expansionSetCode".to_string(), json!(set_code));
    map.insert("cardNumber".to_string(), json!(card_number));
    map.insert("usesVariousArt".to_string(), json!(false));
    map.insert("rules".to_string(), json!(rules));
    map.insert("power".to_string(), json!(power));
    map.insert("toughness".to_string(), json!(toughness));
    map.insert("loyalty".to_string(), json!(loyalty));
    if !loyalty.is_empty() {
        map.insert("startingLoyalty".to_string(), json!(loyalty));
    }
    map.insert("defense".to_string(), json!(defense));
    if !defense.is_empty() {
        map.insert("startingDefense".to_string(), json!(defense));
    }
    map.insert("cardTypes".to_string(), json!(card_types));
    map.insert("subTypes".to_string(), json!(sub_types));
    map.insert("superTypes".to_string(), json!(super_types));
    map.insert("color".to_string(), color_obj.clone());
    map.insert("frameColor".to_string(), color_obj);
    map.insert("frameStyle".to_string(), json!(frame_style));
    map.insert("manaCostLeftStr".to_string(), json!(mana_cost_left));
    map.insert("manaCostRightStr".to_string(), json!(mana_cost_right));
    map.insert("manaValue".to_string(), json!(mana_value));
    map.insert("rarity".to_string(), json!(rarity));
    map.insert("mageObjectType".to_string(), json!("CARD"));
    map.insert("isAbility".to_string(), json!(false));
    map.insert("isToken".to_string(), json!(false));
    map.insert("imageFileName".to_string(), json!(""));
    map.insert("imageNumber".to_string(), json!(0));
    map.insert("extraDeckCard".to_string(), json!(extra_deck));
    map.insert("transformable".to_string(), json!(transformable));
    if let Some(second) = second_card_face {
        map.insert("secondCardFace".to_string(), second);
    }
    map.insert("transformed".to_string(), json!(false));
    map.insert("backFace".to_string(), json!(back_face));
    map.insert("flipCard".to_string(), json!(flip_card));
    map.insert("faceDown".to_string(), json!(false));
    if let Some(alt) = alternate_name {
        map.insert("alternateName".to_string(), json!(alt));
    }
    map.insert("isDoubleFacedCard".to_string(), json!(is_double_faced));
    if let Some(s) = split {
        map.insert("isSplitCard".to_string(), json!(s.is_split_card));
        map.insert("leftSplitName".to_string(), json!(s.left_name));
        map.insert("leftSplitCostsStr".to_string(), json!(s.left_cost));
        map.insert("leftSplitRules".to_string(), json!(s.left_rules));
        map.insert("leftSplitTypeLine".to_string(), json!(s.left_type_line));
        map.insert("rightSplitName".to_string(), json!(s.right_name));
        map.insert("rightSplitCostsStr".to_string(), json!(s.right_cost));
        map.insert("rightSplitRules".to_string(), json!(s.right_rules));
        map.insert("rightSplitTypeLine".to_string(), json!(s.right_type_line));
        if let Some(st) = &s.right_spell_type {
            map.insert("rightSplitSpellType".to_string(), json!(st));
        }
    } else {
        map.insert("isSplitCard".to_string(), json!(false));
    }
    map.insert("artRect".to_string(), json!("NORMAL"));
    map.insert("controlledByOwner".to_string(), json!(true));
    map.insert("rotate".to_string(), json!(false));
    map.insert("hideInfo".to_string(), json!(false));
    map.insert("canAttack".to_string(), json!(false));
    map.insert("canBlock".to_string(), json!(false));
    map.insert("inViewerOnly".to_string(), json!(false));
    map.insert("paid".to_string(), json!(false));
    map.insert("originalColorIdentity".to_string(), json!(identity_letters(identity)));
    map.insert("originalIsCopy".to_string(), json!(false));
    map.insert("cardIcons".to_string(), json!([]));
    Value::Object(map)
}

fn color_object(bits: u8) -> Value {
    json!({
        "white": (bits & WHITE) != 0,
        "blue": (bits & BLUE) != 0,
        "black": (bits & BLACK) != 0,
        "red": (bits & RED) != 0,
        "green": (bits & GREEN) != 0,
    })
}

fn identity_letters(bits: u8) -> String {
    let mut s = String::with_capacity(5);
    if (bits & WHITE) != 0 {
        s.push('W');
    }
    if (bits & BLUE) != 0 {
        s.push('U');
    }
    if (bits & BLACK) != 0 {
        s.push('B');
    }
    if (bits & RED) != 0 {
        s.push('R');
    }
    if (bits & GREEN) != 0 {
        s.push('G');
    }
    s
}

fn color_bits(letters: &[String]) -> u8 {
    let mut bits = 0u8;
    for l in letters {
        match l.as_str() {
            "W" | "w" => bits |= WHITE,
            "U" | "u" => bits |= BLUE,
            "B" | "b" => bits |= BLACK,
            "R" | "r" => bits |= RED,
            "G" | "g" => bits |= GREEN,
            _ => {}
        }
    }
    bits
}

fn parse_type_line(type_line: &str) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let mut super_types = Vec::new();
    let mut card_types = Vec::new();
    let mut sub_type_enums = Vec::new();
    let mut sub_type_texts = Vec::new();

    // Scryfall uses U+2014 to separate types from subtypes.
    let (left, right) = if let Some((l, r)) = type_line.split_once('\u{2014}') {
        (l.trim(), Some(r.trim()))
    } else if let Some((l, r)) = type_line.split_once(" - ") {
        (l.trim(), Some(r.trim()))
    } else {
        (type_line.trim(), None)
    };

    for token in left.split_whitespace() {
        if let Some(st) = super_type_enum(token) {
            super_types.push(st.to_string());
        } else if let Some(ct) = card_type_enum(token) {
            card_types.push(ct.to_string());
        }
    }

    if let Some(right) = right {
        let tokens: Vec<&str> = right.split_whitespace().collect();
        let mut i = 0;
        while i < tokens.len() {
            // Handle two-word subtypes like "Time Lord".
            if i + 1 < tokens.len() {
                let pair = format!("{} {}", tokens[i], tokens[i + 1]);
                if let Some((e, t)) = sub_type_entry(&pair) {
                    sub_type_enums.push(e.to_string());
                    sub_type_texts.push(t.to_string());
                    i += 2;
                    continue;
                }
            }
            if let Some((e, t)) = sub_type_entry(tokens[i]) {
                sub_type_enums.push(e.to_string());
                sub_type_texts.push(t.to_string());
            } else {
                sub_type_enums.push(tokens[i].to_ascii_uppercase().replace(['-', '\''], "_"));
                sub_type_texts.push(tokens[i].to_string());
            }
            i += 1;
        }
    }

    (super_types, card_types, sub_type_enums, sub_type_texts)
}

fn is_basic_land(name: &str, super_types: &[String], card_types: &[String]) -> bool {
    if super_types.iter().any(|s| s == "BASIC") && card_types.iter().any(|c| c == "LAND") {
        return true;
    }
    matches!(
        name,
        "Plains"
            | "Island"
            | "Swamp"
            | "Mountain"
            | "Forest"
            | "Wastes"
            | "Snow-Covered Plains"
            | "Snow-Covered Island"
            | "Snow-Covered Swamp"
            | "Snow-Covered Mountain"
            | "Snow-Covered Forest"
            | "Snow-Covered Wastes"
    )
}

fn normalize_rarity(raw: &str, name: &str, super_types: &[String], card_types: &[String]) -> String {
    if is_basic_land(name, super_types, card_types) {
        return "LAND".to_string();
    }
    match raw.to_ascii_lowercase().as_str() {
        "land" => "LAND".to_string(),
        "common" => "COMMON".to_string(),
        "uncommon" => "UNCOMMON".to_string(),
        "rare" => "RARE".to_string(),
        "mythic" => "MYTHIC".to_string(),
        "special" => "SPECIAL".to_string(),
        "bonus" => "BONUS".to_string(),
        _ => "COMMON".to_string(),
    }
}

fn is_extra_deck(card_types: &[String], sub_type_enums: &[String]) -> bool {
    card_types
        .iter()
        .any(|t| matches!(t.as_str(), "CONSPIRACY" | "DUNGEON" | "PHENOMENON" | "PLANE" | "SCHEME" | "VANGUARD"))
        || sub_type_enums.iter().any(|s| matches!(s.as_str(), "ATTRACTION" | "CONTRAPTION"))
}

/// Exact port of `CommanderBrackets.isMassLandDestruction`.
pub fn is_mass_land_destruction(lower_rule: &str) -> bool {
    (lower_rule.contains("destroy") || lower_rule.contains("sacrifice"))
        && (lower_rule.contains("all") || lower_rule.contains("x target") || lower_rule.contains("{x} target"))
        && (lower_rule.contains("lands")
            || lower_rule.contains("plains")
            || lower_rule.contains("island")
            || lower_rule.contains("swamp")
            || lower_rule.contains("mountain")
            || lower_rule.contains("forest"))
}

fn compute_commander_flags(
    super_types: &[String],
    card_types: &[String],
    sub_type_enums: &[String],
    keywords: &[String],
    rules: &[String],
    has_pt: bool,
) -> u32 {
    let mut flags = 0u32;
    if super_types.iter().any(|s| s == "LEGENDARY") {
        flags |= cmd_flags::LEGENDARY;
    }
    if card_types.iter().any(|t| t == "CREATURE") {
        flags |= cmd_flags::CREATURE;
    }
    if card_types.iter().any(|t| t == "PLANESWALKER") {
        flags |= cmd_flags::PLANESWALKER;
    }
    if sub_type_enums.iter().any(|s| s == "VEHICLE") {
        flags |= cmd_flags::VEHICLE;
    }
    if sub_type_enums.iter().any(|s| s == "BACKGROUND") {
        flags |= cmd_flags::BACKGROUND;
    }
    if card_types.iter().any(|t| t == "INSTANT" || t == "SORCERY") {
        flags |= cmd_flags::INSTANT_OR_SORCERY;
    }
    if sub_type_enums.iter().any(|s| s == "TIME_LORD") && sub_type_enums.iter().any(|s| s == "DOCTOR") {
        flags |= cmd_flags::DOCTOR;
    }

    let kw_lower: Vec<String> = keywords.iter().map(|k| k.to_ascii_lowercase()).collect();
    let rules_lower: Vec<String> = rules.iter().map(|r| r.to_ascii_lowercase()).collect();
    let joined = rules_lower.join("\n");

    if joined.contains("can be your commander") {
        flags |= cmd_flags::CAN_BE_COMMANDER;
    }
    if kw_lower.iter().any(|k| k == "companion") || rules_lower.iter().any(|r| r.starts_with("companion ")) {
        flags |= cmd_flags::COMPANION;
    }
    if kw_lower.iter().any(|k| k == "partner")
        || rules_lower.iter().any(|r| r == "partner" || r.starts_with("partner ("))
    {
        flags |= cmd_flags::PARTNER;
    }
    if kw_lower.iter().any(|k| k == "choose a background") || joined.contains("choose a background") {
        flags |= cmd_flags::CHOOSE_BACKGROUND;
    }
    if kw_lower.iter().any(|k| k == "doctor's companion") || joined.contains("doctor's companion") {
        flags |= cmd_flags::DOCTORS_COMPANION;
    }
    if joined.contains("choose a color before the game begins") {
        flags |= cmd_flags::PIPER;
    }
    if sub_type_enums.iter().any(|s| s == "SPACECRAFT") && has_pt && joined.contains("station") {
        flags |= cmd_flags::SPACECRAFT_PT;
    }
    if kw_lower.iter().any(|k| k == "partner with" || k == "friends forever")
        || joined.contains("partner with ")
        || joined.contains("friends forever")
        || joined.contains("partner \u{2014}")
    {
        flags |= cmd_flags::PARTNER_WITH;
    }

    flags
}

fn split_rules(text: &str) -> Vec<String> {
    text.lines().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string).collect()
}

pub fn parse_card_number_int(number: &str) -> i32 {
    let digits: String =
        number.chars().skip_while(|c| !c.is_ascii_digit()).take_while(|c| c.is_ascii_digit()).collect();
    digits.parse::<i32>().unwrap_or(0)
}

fn parse_mana_symbols(cost: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = cost.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            if let Some(end) = cost[i + 1..].find('}') {
                out.push(cost[i..=i + 1 + end].to_string());
                i += end + 2;
                continue;
            }
        }
        i += 1;
    }
    out
}

fn mana_value_from_cost(symbols: &[String]) -> i32 {
    let mut mv = 0i32;
    for sym in symbols {
        let inner = sym.trim_start_matches('{').trim_end_matches('}');
        if inner == "X" || inner == "Y" || inner == "Z" {
            continue;
        }
        if let Ok(n) = inner.parse::<i32>() {
            mv += n;
        } else if let Some((a, b)) = inner.split_once('/') {
            let va = a.parse::<i32>().unwrap_or(1);
            let vb = b.parse::<i32>().unwrap_or(1);
            mv += va.max(vb);
        } else {
            mv += 1;
        }
    }
    mv
}

fn colors_from_mana_symbols(symbols: &[String]) -> u8 {
    let mut bits = 0u8;
    for sym in symbols {
        for ch in sym.chars() {
            match ch {
                'W' => bits |= WHITE,
                'U' => bits |= BLUE,
                'B' => bits |= BLACK,
                'R' => bits |= RED,
                'G' => bits |= GREEN,
                _ => {}
            }
        }
    }
    bits
}

fn value_to_stat(v: Option<&Value>) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Number(n)) => n.to_string(),
        _ => String::new(),
    }
}

fn strip_html_tags(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out.replace("&mdash;", "-").trim().to_string()
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

/// Builds a deflate preset dictionary up to 32 KiB from evenly spaced card views (`CatalogExport.dictionary`).
pub fn build_dictionary(records: &[PrintingRecord]) -> Vec<u8> {
    if records.is_empty() {
        return Vec::new();
    }
    let mut buf = Vec::new();
    let step = (records.len() / 24).max(1);
    for rec in records.iter().step_by(step) {
        buf.extend_from_slice(&rec.view_json);
    }
    if buf.len() > 32_768 {
        buf.split_off(buf.len() - 32_768)
    } else {
        buf
    }
}

/// Raw deflate with a preset dictionary (`CatalogExport.Printings.compress`), readable by `playmat_platform::catalog::inflate`.
pub fn compress_view(view: &[u8], dictionary: &[u8]) -> Result<Vec<u8>> {
    let mut deflater = Compress::new(Compression::best(), false);
    if !dictionary.is_empty() {
        deflater.set_dictionary(dictionary)?;
    }
    let mut out = Vec::with_capacity(view.len().min(4096).max(256));
    loop {
        out.reserve(4096);
        let in_pos = deflater.total_in() as usize;
        let status = deflater.compress_vec(&view[in_pos..], &mut out, FlushCompress::Finish)?;
        match status {
            Status::StreamEnd => return Ok(out),
            Status::Ok | Status::BufError => {
                if out.len() > view.len().saturating_mul(2).saturating_add(65_536) {
                    anyhow::bail!("deflate compression did not terminate");
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::{Decompress, FlushDecompress};

    #[test]
    fn compress_and_inflate_round_trip() {
        let dict = br#"{"name":"Lightning Bolt","rules":["Lightning Bolt deals 3 damage to any target."]}"#;
        let view = br#"{"name":"Lightning Strike","rules":["Lightning Strike deals 3 damage to any target."]}"#;
        let compressed = compress_view(view, dict).unwrap();
        let mut inflater = Decompress::new(false);
        inflater.set_dictionary(dict).unwrap();
        let mut out = Vec::new();
        loop {
            out.reserve(1024);
            let read = inflater.total_in() as usize;
            let status = inflater.decompress_vec(&compressed[read..], &mut out, FlushDecompress::Finish).unwrap();
            if status == Status::StreamEnd {
                break;
            }
        }
        assert_eq!(out, view);
    }

    #[test]
    fn parses_type_lines() {
        let (sup, ct, se, st) = parse_type_line("Legendary Creature \u{2014} Time Lord Doctor");
        assert_eq!(sup, vec!["LEGENDARY"]);
        assert_eq!(ct, vec!["CREATURE"]);
        assert_eq!(se, vec!["TIME_LORD", "DOCTOR"]);
        assert_eq!(st, vec!["Time Lord", "Doctor"]);
    }

    #[test]
    fn detects_mld() {
        assert!(is_mass_land_destruction("destroy all lands."));
        assert!(!is_mass_land_destruction("destroy target land."));
    }
}
