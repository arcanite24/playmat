//! Veteran Brawlers: "Veteran Brawlers can't attack if defending player controls an untapped land.
//! Veteran Brawlers can't block if you control an untapped land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "VeteranBrawlers.VeteranBrawlersCantBlockEffect",
    applies,
    &[Restrict::CantBlock(cant_block)],
)
.args(&["filter"])];

fn applies(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn cant_block(game: &Game, cx: &StaticCx, blocker: ObjId, _attacker: ObjId) -> bool {
    let controller = game.obj(blocker).controller;
    game.battlefield.iter().any(|&p| {
        game.obj(p).controller == controller && cx.matches(game, 0, p)
    })
}
