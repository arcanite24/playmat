//! Coat of Arms: "Each creature gets +1/+1 for each other creature on the battlefield that shares at least one
//! creature type with it."

use super::invasion_of_new_capenna::share_creature_types;
use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "CoatOfArms.CoatOfArmsEffect",
    is_creature_on_bf,
    Layer::ModifyPt(shared_type_boost),
)];

/// Matches every creature on the battlefield while Coat of Arms remains on the battlefield.
fn is_creature_on_bf(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
}

/// Counts other creatures on the battlefield sharing at least one creature type with `id`.
fn shared_type_boost(game: &Game, _cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&other| {
            other != id && game.has_type(other, CardType::Creature) && share_creature_types(game, id, other)
        })
        .count() as i32;
    (count, count)
}
