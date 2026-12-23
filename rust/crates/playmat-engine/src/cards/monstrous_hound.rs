//! Monstrous Hound:
//! - "Monstrous Hound can't attack unless you control more lands than defending player."
//! - "Monstrous Hound can't block unless you control more lands than attacking player."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::restriction(
        "MonstrousHound.CantAttackUnlessControllerControlsMoreLandsEffect",
        applies_self,
        &[Restrict::CantAttack(cant_attack)],
    ),
    Handler::restriction(
        "MonstrousHound.CantBlockUnlessControllerControlsMoreLandsEffect",
        applies_self,
        &[Restrict::CantBlock(cant_block)],
    ),
];

fn applies_self(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn land_count(game: &Game, seat: Seat) -> usize {
    game.battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == seat && game.has_type(id, CardType::Land))
        .count()
}

fn cant_attack(game: &Game, cx: &StaticCx, _attacker: ObjId) -> bool {
    let opp = game.opponent(cx.controller);
    land_count(game, cx.controller) <= land_count(game, opp)
}

fn cant_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    let att_ctrl = game.obj(attacker).controller;
    land_count(game, cx.controller) <= land_count(game, att_ctrl)
}
