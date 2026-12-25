//! Fear of Abduction: "As an additional cost to cast this spell, exile a creature you control. Flying. When Fear
//! of Abduction enters, exile target creature an opponent controls. When Fear of Abduction leaves the battlefield,
//! put each card exiled with it into its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("FearOfAbduction.FearOfAbductionExileEffect", exile_target),
    Handler::effect("FearOfAbduction.FearOfAbductionReturnEffect", return_exiled),
];

fn exile_target(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let (src, zcc) = cx.source;
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        game.obj_mut(target).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, target));
    }
    Some(())
}

fn return_exiled(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let prev_zcc = zcc.saturating_sub(1);
    let cast_zcc = zcc.saturating_sub(2);
    let matches_zcc = |z: u32| z == zcc || z == prev_zcc || z == cast_zcc;
    let mut to_return: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let o = game.obj(c);
            o.zone == Zone::Exile && o.exiled_with.is_some_and(|(s, z)| s == src && matches_zcc(z))
        })
        .collect();
    for &(s, z, c) in &game.exiled_for_source {
        if s == src && matches_zcc(z) && game.obj(c).zone == Zone::Exile && !to_return.contains(&c) {
            to_return.push(c);
        }
    }
    for c in to_return {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
