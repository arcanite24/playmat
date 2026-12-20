//! Slivdrazi Monstrosity: "Eldrazi you control are Slivers in addition to their other types. Slivers you control have
//! devoid and annihilator 1. {3}: Create a 1/1 colorless Eldrazi Sliver creature token. It has 'Sacrifice this
//! creature: Add {C}.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SlivdraziMonstrosity.SlivdraziMonstrosityEffect",
    controlled_sliver,
    Layer::Color(colorless),
)
.and_layers(&[Layer::Ability(devoid)])];

/// Matches Slivers you control on the battlefield while Slivdrazi Monstrosity remains on the battlefield.
fn controlled_sliver(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_subtype(id, "Sliver")
}

/// Makes affected Slivers colorless in Layer 5, matching the card's ruling.
fn colorless(_: &Game, _: &StaticCx, _: ObjId) -> Option<(Vec<Color>, bool)> {
    Some((Vec::new(), true))
}

/// Grants `DevoidAbility` in Layer 6.
fn devoid(_: &Game, _: &StaticCx, _: ObjId) -> Vec<AbilityDef> {
    vec![AbilityDef::DevoidAbility]
}
