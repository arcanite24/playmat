//! Deepglow Skate: "When Deepglow Skate enters the battlefield, double the number of each kind of counter on any
//! number of target permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DeepglowSkate.DeepglowSkateEffect", apply)];

/// Doubles the number of each kind of counter currently on each targeted permanent.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    for target in cx.objs(0) {
        if game.obj(target).zone != Zone::Battlefield {
            continue;
        }
        let counters = game.obj(target).counters.clone();
        for (name, count) in counters {
            if count > 0 {
                put_counters(game, target, &name, count, you);
            }
        }
    }
    Some(())
}
