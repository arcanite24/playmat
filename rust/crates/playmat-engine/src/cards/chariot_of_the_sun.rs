//! Chariot of the Sun: "{2}, {T}: Until end of turn, target creature you control gains flying and its toughness
//! becomes 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "ChariotOfTheSun.ChariotOfTheSunEffect",
    is_target,
    Layer::SetToughness(one),
)];

/// Matches the targeted creature while it remains the same permanent on the battlefield.
fn is_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.target_obj(game, 0) == Some(id)
}

/// Sets base toughness to 1 in Layer 7b.
fn one(_: &Game, _: &StaticCx, _: ObjId) -> i32 {
    1
}
