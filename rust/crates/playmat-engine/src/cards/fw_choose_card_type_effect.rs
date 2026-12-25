//! `ChooseCardTypeEffect(outcome[, cardTypes])`: prompts the controller to choose a card type
//! and records it on the source object's `chosen_type` (Cloud Key, Archon of Valor's Reach, Serra's Emissary).

use super::*;

const CARD_TYPES: &[&str] = &[
    "Artifact",
    "Battle",
    "Conspiracy",
    "Creature",
    "Dungeon",
    "Enchantment",
    "Instant",
    "Kindred",
    "Land",
    "Phenomenon",
    "Plane",
    "Planeswalker",
    "Scheme",
    "Sorcery",
    "Vanguard",
];

pub const HANDLERS: &[Handler] = &[Handler::effect("ChooseCardTypeEffect", apply).args(&[
    "one_of:Outcome.Benefit|Outcome.Neutral|Outcome.Detriment",
    "one_of:Arrays.asList(CardType.ARTIFACT,CardType.CREATURE,CardType.ENCHANTMENT,CardType.INSTANT,CardType.SORCERY)|Arrays.asList(CardType.ARTIFACT,CardType.ENCHANTMENT,CardType.INSTANT,CardType.SORCERY,CardType.PLANESWALKER)",
])];

fn card_type_display(java_name: &str) -> Option<&'static str> {
    match java_name {
        "ARTIFACT" => Some("Artifact"),
        "BATTLE" => Some("Battle"),
        "CONSPIRACY" => Some("Conspiracy"),
        "CREATURE" => Some("Creature"),
        "DUNGEON" => Some("Dungeon"),
        "ENCHANTMENT" => Some("Enchantment"),
        "INSTANT" => Some("Instant"),
        "KINDRED" => Some("Kindred"),
        "LAND" => Some("Land"),
        "PHENOMENON" => Some("Phenomenon"),
        "PLANE" => Some("Plane"),
        "PLANESWALKER" => Some("Planeswalker"),
        "SCHEME" => Some("Scheme"),
        "SORCERY" => Some("Sorcery"),
        "VANGUARD" => Some("Vanguard"),
        _ => None,
    }
}

fn parse_choices(arg: Option<&str>) -> Vec<String> {
    let Some(raw) = arg else {
        return CARD_TYPES.iter().map(|s| (*s).to_string()).collect();
    };
    let mut out = Vec::new();
    for part in raw.split("CardType.").skip(1) {
        let name: String = part.chars().take_while(|c| c.is_ascii_uppercase() || *c == '_').collect();
        if let Some(display) = card_type_display(&name) {
            if !out.iter().any(|s| s == display) {
                out.push(display.to_string());
            }
        }
    }
    if out.is_empty() {
        CARD_TYPES.iter().map(|s| (*s).to_string()).collect()
    } else {
        out
    }
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let id = cx.source_id();
    let choices = parse_choices(cx.args.get(1).map(|s| s.as_str()));
    let q = Query::Choice { message: "Choose a card type".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if log::kept(game) {
        let line = format!("{}: {} has chosen: {}", log::object(game, id), log::player(you), chosen);
        log::inform(game, line);
    }
    game.obj_mut(id).add_info("chosen type", &format!("Chosen type: {}", chosen));
    game.obj_mut(id).chosen_type = Some(chosen);
    Some(())
}
