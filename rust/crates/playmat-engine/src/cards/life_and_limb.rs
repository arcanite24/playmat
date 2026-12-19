//! Life and Limb: "All Forests and all Saprolings are 1/1 green Saproling creatures and Forest lands in addition to
//! their other types."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "LifeAndLimb.LifeAndLimbEffect",
    forest_or_saproling,
    Layer::CardType(add_types),
)
.and_layers(&[
    Layer::Type(add_subtypes),
    Layer::Color(set_green),
    Layer::Ability(add_green_mana),
    Layer::SetPt(one_one),
])];

/// Matches every Forest or Saproling on the battlefield while Life and Limb is on the battlefield.
fn forest_or_saproling(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && (game.has_subtype(id, "Forest") || game.has_subtype(id, "Saproling"))
}

/// Adds Creature and Land card types in Layer 4.
fn add_types(_: &Game, _: &StaticCx, _: ObjId) -> Vec<CardType> {
    vec![CardType::Creature, CardType::Land]
}

/// Adds Saproling and Forest subtypes in Layer 4.
fn add_subtypes(_: &Game, _: &StaticCx, _: ObjId) -> Vec<String> {
    vec!["Saproling".into(), "Forest".into()]
}

/// Sets color to green in Layer 5 (replacing previous colors, matching `setColor(ObjectColor.GREEN)`).
fn set_green(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((vec![Color::G], true))
}

/// Grants `{T}: Add {G}` (inherent to Forest) unless the permanent already has a green mana ability.
fn add_green_mana(game: &Game, _: &StaticCx, id: ObjId) -> Vec<AbilityDef> {
    if game.obj(id).def.abilities.iter().any(|a| matches!(a, AbilityDef::GreenManaAbility { .. })) {
        Vec::new()
    } else {
        vec![AbilityDef::GreenManaAbility { effects: Vec::new(), cost: Vec::new() }]
    }
}

/// Sets base power and toughness to 1/1 in Layer 7b.
fn one_one(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}
