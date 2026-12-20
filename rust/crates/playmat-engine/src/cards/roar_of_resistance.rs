//! Roar of Resistance: "Creature tokens you control have haste. Whenever one or more creatures attack, you may pay
//! {1}{R}. If you do, creatures attacking your opponents and/or planeswalkers they control get +2/+0 until end of
//! turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RoarOfResistance.RoarOfResistanceTriggeredAbility",
        "/* $0 */ new AureliaTheLawAboveTriggeredAbility($1, 1)",
        any_batch,
    ),
    Handler::predicate("RoarOfResistance.RoarOfResistancePredicate", attacking_opponent_or_their_pw),
];

/// Matches creatures attacking an opponent or a planeswalker controlled by an opponent.
fn attacking_opponent_or_their_pw(game: &Game, you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if let Some((pw, _)) = o.attacking_pw {
        game.obj(pw).zone == Zone::Battlefield && game.obj(pw).controller != you
    } else {
        o.attacking.is_some_and(|p| p != you)
    }
}
