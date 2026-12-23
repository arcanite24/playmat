//! `SourceIsEquiped`: the source permanent has at least one Equipment attached to it.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("SourceIsEquiped", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield {
        return false;
    }
    let zcc = o.zcc;
    game.battlefield.iter().any(|&id| {
        game.obj(id).attached_to == Some((source, zcc)) && game.has_subtype(id, "Equipment")
    })
}
