//! Nightcreep: "Until end of turn, all creatures become black and all lands become Swamps."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "Nightcreep.NightcreepCreatureEffect",
        affects_target,
        Layer::Color(become_black),
    )
    .on_start(start_creatures),
    Handler::continuous(
        "Nightcreep.NightcreepLandEffect",
        affects_target,
        Layer::SetSubTypes(become_swamp),
    )
    .and_layers(&[Layer::LoseAllAbilities, Layer::Ability(swamp_mana)])
    .on_start(start_lands),
];

fn start_creatures(game: &mut Game, _d: &mut dyn Decider, _cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let targets = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Creature))
        .map(|o| (Target::Obj(o), game.obj(o).zcc))
        .collect();
    Some(targets)
}

fn start_lands(game: &mut Game, _d: &mut dyn Decider, _cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let targets = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| !game.obj(o).phased_out && game.has_type(o, CardType::Land))
        .map(|o| (Target::Obj(o), game.obj(o).zcc))
        .collect();
    Some(targets)
}

fn affects_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && cx.targets.iter().any(|&(t, z)| t == Target::Obj(id) && game.obj(id).zcc == z)
}

fn become_black(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::B], true))
}

fn become_swamp(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Option<Vec<String>> {
    Some(vec!["Swamp".into()])
}

fn swamp_mana(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::BlackManaAbility { effects: Vec::new(), cost: Vec::new() }]
}
