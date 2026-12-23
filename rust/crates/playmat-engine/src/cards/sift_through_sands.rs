//! Sift Through Sands: "If you've cast a spell named Peer Through Depths and a spell named Reach Through Mists this
//! turn, you may search your library for a card named The Unspeakable, put it onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "SiftThroughSands.SiftThroughSandsCondition",
    cast_both,
)];

fn cast_both(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut peer = false;
    let mut reach = false;
    for s in &game.watch.spells {
        if s.caster == you {
            match game.obj(s.card).name() {
                "Peer Through Depths" => peer = true,
                "Reach Through Mists" => reach = true,
                _ => {}
            }
        }
    }
    peer && reach
}
