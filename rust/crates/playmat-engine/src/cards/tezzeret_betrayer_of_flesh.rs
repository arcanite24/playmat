//! Tezzeret, Betrayer of Flesh: "The first activated ability of an artifact you activate each turn costs {2} less to
//! activate.
//! -2: Target artifact becomes an artifact creature. If it isn't a Vehicle, it has base power and toughness 4/4."

use super::*;
use crate::card::ManaCost;

const TYPE_LAYERS: &[Layer] = &[Layer::SetPt(set_pt)];

pub const HANDLERS: &[Handler] = &[
    Handler::cost("TezzeretBetrayerOfFlesh.TezzeretBetrayerOfFleshReductionEffect", CostKind::Reduce, cost_applies, cost_reduce),
    Handler::continuous("TezzeretBetrayerOfFlesh.TezzeretBetrayerOfFleshTypeEffect", type_affects, Layer::CardType(add_types))
        .and_layers(TYPE_LAYERS)
        .lasting(),
];

/// Applies to the first activated ability of an artifact you activate each turn.
fn cost_applies(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    if of.seat != cx.controller || of.ability.is_none() {
        return false;
    }
    if !game.has_type(of.card, CardType::Artifact) {
        return false;
    }
    !game.activated_this_turn.iter().any(|&(o, _)| {
        let obj = game.obj(o);
        obj.controller == cx.controller && obj.def.types.contains(&CardType::Artifact)
    })
}

/// Reduces the generic mana cost by {2}.
fn cost_reduce(_game: &Game, _cx: &StaticCx, _of: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(2);
}

/// Affects the targeted artifact while it remains on the battlefield.
fn type_affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

/// Makes the target an artifact creature.
fn add_types(_game: &Game, _cx: &StaticCx, _id: ObjId) -> Vec<CardType> {
    vec![CardType::Artifact, CardType::Creature]
}

/// Sets base power and toughness to 4/4 unless the artifact is a Vehicle.
fn set_pt(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let o = game.obj(id);
    if o.def.subtypes.iter().any(|s| s == "Vehicle") {
        (o.def.power, o.def.toughness)
    } else {
        (4, 4)
    }
}
