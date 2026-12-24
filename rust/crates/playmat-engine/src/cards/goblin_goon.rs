//! Goblin Goon: "Goblin Goon can't attack unless you control more creatures than defending player. Goblin Goon can't
//! block unless you control more creatures than attacking player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "GoblinGoon.GoblinGoonCantAttackEffect",
        is_self,
        &[Restrict::CantAttack(cant_attack)],
    ),
    Handler::restriction(
        "GoblinGoon.GoblinGoonCantBlockEffect",
        is_self,
        &[Restrict::CantBlock(cant_block)],
    ),
];

fn is_self(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn creature_count(game: &Game, seat: Seat) -> usize {
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == seat && game.has_type(id, CardType::Creature))
        .count()
}

fn cant_attack(game: &Game, cx: &StaticCx, _attacker: ObjId) -> bool {
    let defender = game.opponent(cx.controller);
    creature_count(game, cx.controller) <= creature_count(game, defender)
}

fn cant_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    let atk_ctrl = game.obj(attacker).controller;
    creature_count(game, cx.controller) <= creature_count(game, atk_ctrl)
}
