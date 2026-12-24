//! Silent Arbiter: "No more than one creature can attack each combat. No more than one creature can block each
//! combat."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "SilentArbiter.SilentArbiterAttackRestrictionEffect",
        on_battlefield,
        &[Restrict::CantAttack(no_more_than_one_attacker)],
    ),
    Handler::restriction(
        "SilentArbiter.SilentArbiterBlockRestrictionEffect",
        on_battlefield,
        &[Restrict::CantBlock(no_more_than_one_blocker)],
    ),
];

fn on_battlefield(game: &Game, cx: &StaticCx, _id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
}

fn no_more_than_one_attacker(game: &Game, _cx: &StaticCx, attacker: ObjId) -> bool {
    !attackers(game).into_iter().all(|a| a == attacker)
}

fn no_more_than_one_blocker(game: &Game, _cx: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    let blocker_ctrl = game.obj(blocker).controller;
    let attacker_ctrl = game.obj(attacker).controller;
    game.battlefield.iter().any(|&b| {
        if b == blocker {
            return false;
        }
        let bo = game.obj(b);
        bo.controller == blocker_ctrl && bo.blocking.iter().any(|&a| game.obj(a).controller == attacker_ctrl)
    })
}
