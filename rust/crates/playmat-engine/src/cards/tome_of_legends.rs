//! Tome of Legends: "This artifact enters with a page counter on it. Whenever your commander enters or attacks, put a
//! page counter on this artifact. {1}, {T}, Remove a page counter from this artifact: Draw a card."
//!
//! `CommanderPredicate`: matches any object marked as a commander (`obj.is_commander`), used by Commander's Plate,
//! Tome of Legends, Jocasta, Automaton Avenger, and Background cards.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate("CommanderPredicate", is_commander),
    Handler::trigger(
        "TomeOfLegends.EntersBattlefieldOrAttacksAllTriggeredAbility",
        "new EntersBattlefieldAllTriggeredAbility($0, $1)",
        always,
    ),
];

/// `CommanderPredicate`: whether the object is a commander
fn is_commander(game: &Game, _: Seat, _: Option<ObjId>, obj: ObjId) -> bool {
    game.obj(obj).is_commander
}

fn always(_: &Game, _: &StackItem) -> bool {
    true
}
