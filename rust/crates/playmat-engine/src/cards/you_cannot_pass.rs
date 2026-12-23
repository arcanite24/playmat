//! You Cannot Pass!: "Destroy target creature that blocked or was blocked by a legendary creature this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("YouCannotPass.YouCannotPassPredicate", check)];

fn is_legendary(game: &Game, id: ObjId, zcc: u32) -> bool {
    let o = game.obj(id);
    if o.zone == Zone::Battlefield && o.zcc == zcc {
        game.has_supertype(id, "LEGENDARY")
    } else {
        o.def.supertypes.iter().any(|s| s == "LEGENDARY")
    }
}

/// True if `id` blocked or was blocked by a legendary creature this turn.
fn check(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let zcc = game.obj(id).zcc;
    game.watch.blocks.iter().any(|&((b, zb), (a, za))| {
        (b == id && zb == zcc && is_legendary(game, a, za)) || (a == id && za == zcc && is_legendary(game, b, zb))
    })
}
