//! Chained Throatseeker: "Infect. Chained Throatseeker can't attack unless defending player is poisoned."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "ChainedThroatseeker.ChainedThroatseekerCantAttackEffect",
    is_self,
    &[Restrict::CantAttack(no_poisoned_opponent)],
)];

fn is_self(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && id == cx.source
}

/// Duel-exact check: `Restrict::CantAttack` has no defender parameter, so this blocks attacking when no living
/// opponent has a poison counter.
fn no_poisoned_opponent(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    let controller = game.obj(id).controller;
    (0..game.seats()).filter(|&s| s != controller && !game.player(s).lost).all(|s| poison(game, s) <= 0)
}
