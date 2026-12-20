//! Training Drone: "Training Drone can't attack or block unless it's equipped."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "TrainingDrone.TrainingDroneEffect",
    self_unequipped,
    &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
)];

/// Applies to Training Drone itself while no Equipment permanent is attached to it.
fn self_unequipped(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && id == cx.source
        && !game.attachments(id).any(|a| game.has_subtype(a, "Equipment"))
}

fn always_attack(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

fn always_block(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
