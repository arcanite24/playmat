//! Bloodthirster: "Bloodthirster can't attack a player it has already attacked this turn."
//! (`BloodthirsterEffect`, `BloodthirsterWatcher`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "Bloodthirster.BloodthirsterEffect",
    applies_self,
    &[Restrict::CantAttack(cant_attack)],
)];

fn applies_self(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn cant_attack(game: &Game, cx: &StaticCx, attacker: ObjId) -> bool {
    let opp = game.opponent(cx.controller);
    let zcc = game.obj(attacker).zcc;
    game.watch.attacked_players.iter().any(|&(a, azcc, p)| a == attacker && azcc == zcc && p == opp)
}
