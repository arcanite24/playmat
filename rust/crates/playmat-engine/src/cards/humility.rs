//! Humility: "All creatures lose all abilities and have base power and toughness 1/1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Humility.HumilityEffect",
    all_creatures,
    Layer::LoseAllAbilities,
)
.args(&["while_on_battlefield"])
.and_layers(&[Layer::SetPt(one_one)])];

/// Matches all creatures on the battlefield while Humility remains on the battlefield.
fn all_creatures(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
}

/// Base power and toughness 1/1 (layer 7b).
fn one_one(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}
