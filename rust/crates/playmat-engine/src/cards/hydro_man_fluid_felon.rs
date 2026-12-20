//! Hydro-Man, Fluid Felon: "At the beginning of your end step, untap Hydro-Man. Until your next turn, he becomes a
//! land and gains \"{T}: Add {U}.\""

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "HydroManFluidFelon.HydroManFluidFelonEffect",
    is_source,
    Layer::SetCardTypes(set_land_type),
)
.on_start(record_source)
.and_layers(&[Layer::SetSubTypes(remove_creature_types), Layer::Ability(blue_mana_ability)])
.until_your_next_turn()];

/// Captures the source permanent's identity and zone-change count when the effect resolves.
fn record_source(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let o = game.obj(cx.source);
    if o.zone == Zone::Battlefield {
        Some(vec![(Target::Obj(cx.source), o.zcc)])
    } else {
        Some(Vec::new())
    }
}

/// Applies only while Hydro-Man remains the same permanent on the battlefield.
fn is_source(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Replaces all card types with Land (layer 4).
fn set_land_type(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<CardType>> {
    Some(vec![CardType::Land])
}

/// Removes all creature subtypes while preserving any non-creature subtypes (layer 4).
fn remove_creature_types(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<String>> {
    let out: Vec<String> = game
        .obj(id)
        .def
        .subtypes
        .iter()
        .filter(|s| crate::card::NON_CREATURE_TYPES.contains(&s.as_str()))
        .cloned()
        .collect();
    Some(out)
}

/// Grants "{T}: Add {U}." (layer 6).
fn blue_mana_ability(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::BlueManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
