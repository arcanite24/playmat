//! Immovable Rod: "{3}{W}, {T}: For as long as Immovable Rod remains tapped, another target permanent loses all
//! abilities and can't attack or block."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous(
        "ImmovableRod.ImmovableRodAbilityEffect",
        affects,
        Layer::LoseAllAbilities,
    )
    .lasting(),
    Handler::restriction(
        "ImmovableRod.ImmovableRodAttackBlockTargetEffect",
        affects,
        &[Restrict::CantAttack(always_attack), Restrict::CantBlock(always_block)],
    )
    .lasting(),
];

fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || !src.tapped {
        return false;
    }
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn always_attack(_game: &Game, _cx: &StaticCx, _attacker: ObjId) -> bool {
    true
}

fn always_block(_game: &Game, _cx: &StaticCx, _blocker: ObjId, _attacker: ObjId) -> bool {
    true
}
