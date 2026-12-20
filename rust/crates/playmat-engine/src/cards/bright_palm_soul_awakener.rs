//! Bright-Palm, Soul Awakener: "Whenever this creature attacks, double the number of +1/+1 counters on target
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrightPalmSoulAwakener.BrightPalmSoulAwakenerEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let count = game.obj(target).counter("+1/+1");
    if count > 0 {
        add_counters_by(game, target, "+1/+1", count, Some(cx.controller()));
    }
    Some(())
}
