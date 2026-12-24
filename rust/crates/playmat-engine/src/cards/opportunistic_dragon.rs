//! Opportunistic Dragon: "When Opportunistic Dragon enters, choose target Human or artifact an opponent controls.
//! For as long as Opportunistic Dragon remains on the battlefield, gain control of that permanent, it loses all
//! abilities, and it can't attack or block."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[
    Handler::effect("OpportunisticDragon.OpportunisticDragonControlEffect", gain_control),
    Handler::continuous(
        "OpportunisticDragon.OpportunisticDragonLoseAbilitiesEffect",
        target_while_source_on_bf,
        Layer::LoseAllAbilities,
    )
    .lasting(),
    Handler::restriction(
        "OpportunisticDragon.OpportunisticDragonAttackBlockEffect",
        target_while_source_on_bf,
        &[Restrict::CantAttack(always_true), Restrict::CantBlock(always_block)],
    )
    .lasting(),
];

fn gain_control(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let before = game.obj(target).controller;
    let target_zcc = game.obj(target).zcc;
    game.control_changes.push(ControlChange {
        target,
        zcc: target_zcc,
        to: you,
        before,
        until: ControlUntil::SourceLeaves(src, cx.source.1),
    });
    if before != you {
        set_controller(game, target, you);
    }
    refresh_control(game);
    Some(())
}

fn target_while_source_on_bf(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield {
        return false;
    }
    cx.target_obj(game, 0) == Some(id) && game.obj(id).zone == Zone::Battlefield
}

fn always_true(_: &Game, _: &StaticCx, _: ObjId) -> bool {
    true
}

fn always_block(_: &Game, _: &StaticCx, _: ObjId, _: ObjId) -> bool {
    true
}
