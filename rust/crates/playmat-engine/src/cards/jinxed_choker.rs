//! Jinxed Choker: "{3}: Put a charge counter on Jinxed Choker or remove one from it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JinxedChoker.JinxedChokerCounterEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if game.obj(src).zone != Zone::Battlefield {
        return Some(());
    }
    if game.obj(src).counter("charge") == 0
        || choose_use(game, d, you, "Put a charge counter on? (No removes one)")?
    {
        put_counters(game, src, "charge", 1, you);
    } else if game.obj(src).counter("charge") > 0 {
        let o = game.obj_mut(src);
        o.add_counters("charge", -1);
        o.counters.retain(|(_, k)| *k > 0);
    }
    Some(())
}
