//! Elanor Gardner: "When Elanor Gardner enters the battlefield, create a Food token. At the beginning of your end
//! step, if you sacrificed a Food this turn, you may search your library for a basic land card, put that card onto
//! the battlefield tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ElanorGardner.ElanorGardnerCondition", check)];

/// True if `you` sacrificed a permanent that had the Food subtype this turn.
fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.sacrificed_objs.iter().any(|&(who, id, zcc)| {
        if who != you {
            return false;
        }
        if let Some(left) = game.watch.left_battlefield.iter().find(|l| l.id == id && l.zcc == zcc) {
            left.subtypes.iter().any(|s| s == "Food")
        } else {
            game.obj(id).def.subtypes.iter().any(|s| s == "Food")
        }
    })
}
