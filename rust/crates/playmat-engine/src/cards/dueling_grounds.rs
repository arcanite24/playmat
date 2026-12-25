//! Dueling Grounds: "No more than one creature can attack each combat. No more than one creature can block each
//! combat."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "DuelingGrounds.NoMoreThanOneCreatureCanAttackEachTurnEffect",
        is_creature,
        &[Restrict::CantAttack(cant_attack)],
    ),
    Handler::restriction(
        "DuelingGrounds.NoMoreThanOneCreatureCanBlockEachTurnEffect",
        is_creature,
        &[Restrict::CantBlock(cant_block)],
    ),
];

fn is_creature(game: &Game, _cx: &StaticCx, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield && game.has_type(id, CardType::Creature)
}

fn cant_attack(game: &Game, _cx: &StaticCx, _attacker: ObjId) -> bool {
    game.battlefield
        .iter()
        .any(|&id| {
            let o = game.obj(id);
            o.attacking.is_some() || o.attacking_pw.is_some()
        })
}

fn cant_block(game: &Game, _cx: &StaticCx, blocker: ObjId, attacker: ObjId) -> bool {
    let blocker_ctrl = game.obj(blocker).controller;
    let attacker_ctrl = game.obj(attacker).controller;
    if blocker_ctrl == attacker_ctrl {
        return false;
    }
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        o.controller == blocker_ctrl && !o.blocking.is_empty()
    })
}
