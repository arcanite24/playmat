//! Ironclaw Curse: "Enchanted creature gets 0/-1. Enchanted creature can't block creatures with power equal to or
//! greater than the enchanted creature's toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::restriction("IronclawCurse.IronclawCurseEffect", applies, &[Restrict::CantBlock(cant_block)])];

fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let aura = game.obj(cx.source);
    aura.zone == Zone::Battlefield
        && aura.attached_to.is_some_and(|(to, zcc)| to == id && game.obj(id).zcc == zcc)
}

fn cant_block(game: &Game, _cx: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    game.power_toughness(attacker).0 >= game.power_toughness(blocker).1
}
