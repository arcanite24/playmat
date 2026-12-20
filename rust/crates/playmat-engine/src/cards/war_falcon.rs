//! War Falcon: "Flying. War Falcon can't attack unless you control a Knight or a Soldier."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("WarFalcon.WarFalconEffect", no_knight_or_soldier, &[Restrict::CantAttack(always)])];

fn no_knight_or_soldier(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
        && !game.battlefield.iter().any(|&p| {
            game.obj(p).controller == cx.controller
                && (game.has_subtype(p, "Knight") || game.has_subtype(p, "Soldier"))
        })
}

fn always(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}
