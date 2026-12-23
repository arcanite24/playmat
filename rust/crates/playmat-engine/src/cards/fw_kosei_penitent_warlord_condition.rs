//! `KoseiPenitentWarlordCondition`: the source permanent has at least one counter, is equipped, and
//! is enchanted.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("KoseiPenitentWarlordCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield {
        return false;
    }
    if !o.counters.iter().any(|(_, n)| *n > 0) {
        return false;
    }
    let zcc = o.zcc;
    let equipped = game.battlefield.iter().any(|&id| {
        game.obj(id).attached_to == Some((source, zcc)) && game.has_subtype(id, "Equipment")
    });
    let enchanted = game.battlefield.iter().any(|&id| {
        game.obj(id).attached_to == Some((source, zcc)) && game.has_subtype(id, "Aura")
    });
    equipped && enchanted
}
