//! Time to Reflect: "Exile target creature that blocked or was blocked by a Zombie this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "TimeToReflect.TimeToReflectAdjuster",
    "new TargetCreaturePermanent()",
    blocked_or_was_blocked_by_zombie,
)];

fn is_zombie(game: &Game, id: ObjId, zcc: u32) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield && o.zcc == zcc {
        return game.has_subtype(id, "Zombie");
    }
    if let Some(seen) = game.watch.left_battlefield.iter().rev().find(|l| l.id == id && l.zcc == zcc) {
        return seen.subtypes.iter().any(|s| s == "Zombie");
    }
    o.def.subtypes.iter().any(|s| s == "Zombie")
}

fn blocked_or_was_blocked_by_zombie(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let o = game.obj(id);
    if o.zone != Zone::Battlefield {
        return false;
    }
    let id_zcc = o.zcc;
    game.watch.blocks.iter().any(|&((b, bz), (a, az))| {
        (b == id && bz == id_zcc && is_zombie(game, a, az))
            || (a == id && az == id_zcc && is_zombie(game, b, bz))
    })
}
