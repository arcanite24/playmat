//! `CanAttackAsThoughItDidntHaveDefenderAllEffect(Duration.EndOfTurn, filter)` (Wakestone Gargoyle):
//! matching permanents can attack this turn as though they didn't have defender. The transpiler handles
//! `Duration.WhileOnBattlefield` natively.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "CanAttackAsThoughItDidntHaveDefenderAllEffect",
    AsThough::NoDefender(applies),
)
.args(&["one_of:Duration.EndOfTurn", "filter"])];

/// Matches battlefield permanents passing the declared filter.
fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && cx.matches(game, 0, id)
}
