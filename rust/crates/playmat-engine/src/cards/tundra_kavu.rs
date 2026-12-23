//! Tundra Kavu: "{T}: Target land becomes a Plains or an Island until end of turn."

use super::*;
use crate::state::ResolvedStatic;

const STATIC_HANDLER: &str = "TundraKavu.TundraKavuStaticEffect";

/// Land subtypes (`SubTypeSet.BasicLandType` and `SubTypeSet.NonBasicLandType`).
const LAND_SUBTYPES: &[&str] = &[
    "Forest",
    "Island",
    "Mountain",
    "Plains",
    "Swamp",
    "Cave",
    "Desert",
    "Gate",
    "Lair",
    "Locus",
    "Mine",
    "Planet",
    "Power-Plant",
    "Sphere",
    "Tower",
    "Town",
    "Urza's",
];

pub const HANDLERS: &[Handler] = &[
    Handler::effect("TundraKavu.TundraKavuEffect", apply),
    Handler::continuous(STATIC_HANDLER, affects, Layer::SetSubTypes(set_subtypes))
        .and_layers(&[Layer::LoseAllAbilities, Layer::Ability(mana_ability)]),
];

/// Chooses Plains or Island and makes the targeted land that basic land type until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = cx.obj(0) else { return Some(()) };
    if game.obj(land).zone != Zone::Battlefield {
        return Some(());
    }
    let choices = vec!["Plains".to_string(), "Island".to_string()];
    let q = Query::Choice { message: "Choose a basic land type".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let zcc = game.obj(land).zcc;
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": STATIC_HANDLER,
        "args": [chosen],
    }))
    .ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp: ts,
        targets: vec![(Target::Obj(land), zcc)],
        until_turn_of: None,
        lasting: false,
    });
    Some(())
}

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn set_subtypes(game: &Game, cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let land_type = cx.args.first()?;
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_SUBTYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == land_type) {
        out.push(land_type.clone());
    }
    Some(out)
}

fn mana_ability(_game: &Game, cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    match cx.args.first().map(|s| s.as_str()) {
        Some("Plains") => vec![AbilityDef::WhiteManaAbility { effects: Vec::new(), cost: Vec::new() }],
        Some("Island") => vec![AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() }],
        _ => Vec::new(),
    }
}
