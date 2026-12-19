//! Craig Boone, Novac Guard: "One for My Baby: Whenever you attack with two or more creatures, put two quest counters
//! on Craig Boone, Novac Guard. When you do, Craig Boone deals damage equal to the number of quest counters on it to up
//! to one target creature unless that creature's controller has Craig Boone deal that much damage to them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CraigBooneNovacGuard.CraigBooneNovacGuardEffect", apply)];

/// deals damage equal to source quest counters (or LKI) to the target creature unless its controller redirects it to themselves
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_id) = cx.obj(0) else { return Some(()) };
    if game.obj(target_id).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let amount = if cx.source_on_battlefield(game) {
        game.obj(src).counter("quest")
    } else {
        game.obj(src).lki_counters.iter().filter(|(n, _)| n == "quest").map(|(_, k)| *k).sum()
    };
    let target_ctrl = game.obj(target_id).controller;
    let message = format!("have {amount} damage be dealt to you instead of {}?", game.obj(target_id).name());
    if choose_use(game, d, target_ctrl, &message)? {
        deal_damage(game, src, Target::Player(target_ctrl), amount, false);
    } else {
        deal_damage(game, src, Target::Obj(target_id), amount, false);
    }
    Some(())
}
