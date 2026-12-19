//! Fangs of Kalonia: "Put a +1/+1 counter on target creature you control, then double the number of +1/+1 counters
//! on each creature that had a +1/+1 counter put on it this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FangsOfKalonia.FangsOfKaloniaEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let mut got_counter = Vec::new();
    for perm in cx.objs(0) {
        if game.obj(perm).zone == Zone::Battlefield && add_counters_by(game, perm, "+1/+1", 1, Some(controller)) > 0 {
            got_counter.push(perm);
        }
    }
    if got_counter.is_empty() {
        return Some(());
    }
    for perm in got_counter {
        if game.obj(perm).zone == Zone::Battlefield {
            let cur = game.obj(perm).counter("+1/+1");
            if cur > 0 {
                add_counters_by(game, perm, "+1/+1", cur, Some(controller));
            }
        }
    }
    Some(())
}
