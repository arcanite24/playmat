//! Caverns of Despair: "World Enchantment. No more than two creatures can attack each combat. No more than two
//! creatures can block each combat."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "CavernsOfDespair.CavernsOfDespairAttackRestrictionEffect",
        always,
        &[Restrict::CantAttack(two_attacking)],
    ),
    Handler::restriction(
        "CavernsOfDespair.CavernsOfDespairBlockRestrictionEffect",
        always,
        &[Restrict::CantBlock(two_blocking)],
    ),
];

fn always(_game: &Game, _cx: &StaticCx, _id: ObjId) -> bool {
    true
}

/// Forbids declaring another attacker once two creatures are already attacking.
fn two_attacking(game: &Game, _cx: &StaticCx, attacker: ObjId) -> bool {
    if game.obj(attacker).attacking.is_some() {
        return false;
    }
    game.battlefield.iter().filter(|&&o| game.obj(o).attacking.is_some()).count() >= 2
}

/// Forbids declaring another blocker once two creatures are already blocking.
fn two_blocking(game: &Game, _cx: &StaticCx, blocker: ObjId, _attacker: ObjId) -> bool {
    if !game.obj(blocker).blocking.is_empty() {
        return false;
    }
    game.battlefield.iter().filter(|&&o| !game.obj(o).blocking.is_empty()).count() >= 2
}
