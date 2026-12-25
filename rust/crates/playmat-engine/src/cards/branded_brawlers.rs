//! Branded Brawlers: "Branded Brawlers can't block if you control an untapped land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "BrandedBrawlers.BrandedBrawlersCantBlockEffect",
    is_self,
    &[Restrict::CantBlock(cant_block)],
)
.args(&["filter"])];

fn is_self(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn cant_block(game: &Game, cx: &StaticCx, blocker: ObjId, _attacker: ObjId) -> bool {
    let ctrl = game.obj(blocker).controller;
    game.battlefield
        .iter()
        .any(|&p| game.obj(p).controller == ctrl && cx.matches(game, 0, p))
}
