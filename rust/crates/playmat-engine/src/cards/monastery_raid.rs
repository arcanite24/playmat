//! Monastery Raid: "Freerunning {X}{R}. Exile the top two cards of your library. If this spell's freerunning cost
//! was paid, exile the top X cards of your library instead. You may play the exiled cards until the end of your
//! next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "MonasteryRaid.MonasteryRaidCondition",
    freerunning_paid,
)];

/// True when this spell was cast for an alternative cost (its freerunning cost).
fn freerunning_paid(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).alternative_paid
}
