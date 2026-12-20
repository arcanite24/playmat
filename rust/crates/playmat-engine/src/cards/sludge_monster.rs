//! Sludge Monster: "Whenever Sludge Monster enters or attacks, put a slime counter on up to one other target
//! creature. Non-Horror creatures with slime counters on them lose all abilities and have base power and toughness
//! 2/2."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "SludgeMonster.SludgeMonsterEffect",
    non_horror_with_slime,
    Layer::LoseAllAbilities,
)
.and_layers(&[Layer::SetPt(two_two)])];

/// Matches non-Horror creatures on the battlefield with at least one slime counter while Sludge Monster is in play.
fn non_horror_with_slime(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.obj(id).counter("slime") > 0
        && game.has_type(id, CardType::Creature)
        && !game.has_subtype(id, "Horror")
}

/// Sets base power and toughness to 2/2 (layer 7b).
fn two_two(_game: &Game, _cx: &StaticCx, _id: ObjId) -> (i32, i32) {
    (2, 2)
}
