//! Orcish Farmer: "{T}: Target land becomes a Swamp until its controller's next untap step."

use super::*;
use crate::state::ResolvedStatic;

const BECOME_SWAMP: &str = "OrcishFarmer.BecomeSwampUntilUntap";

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
    Handler::effect("OrcishFarmer.OrcishFarmerEffect", apply),
    Handler::continuous(BECOME_SWAMP, is_target, Layer::SetSubTypes(set_swamp))
        .and_layers(&[Layer::LoseAllAbilities, Layer::Ability(black_mana)])
        .lasting(),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let o = game.obj(target);
    if o.zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = o.zcc;
    let owner_ctrl = o.controller;
    let eff: EffectDef =
        serde_json::from_value(serde_json::json!({"class": "CardStatic", "handler": BECOME_SWAMP})).ok()?;
    let timestamp = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect: eff,
        source: cx.source_id(),
        controller: cx.controller(),
        timestamp,
        targets: vec![(Target::Obj(target), zcc)],
        until_turn_of: Some(owner_ctrl),
        lasting: true,
    });
    Some(())
}

fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn set_swamp(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let mut out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| !LAND_SUBTYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    if !out.iter().any(|s| s == "Swamp") {
        out.push("Swamp".into());
    }
    Some(out)
}

fn black_mana(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::BlackManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
