//! Gilder Bairn: "{2}{G/U}, {Q}: For each counter on target permanent, put another of those counters on that
//! permanent."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("GilderBairn.GilderBairnEffect", apply)];

/// Doubles the number of each kind of counter on the target permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let existing: Vec<(String, i32)> = game.obj(target).counters.clone();
    for (name, count) in existing {
        if count > 0 {
            put_counters(game, target, &name, count, cx.controller());
        }
    }
    Some(())
}
