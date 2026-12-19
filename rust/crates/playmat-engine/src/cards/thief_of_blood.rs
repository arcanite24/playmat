//! Thief of Blood: "Flying. As Thief of Blood enters the battlefield, remove all counters from all permanents.
//! Thief of Blood enters the battlefield with a +1/+1 counter on it for each counter removed this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ThiefOfBlood.ThiefOfBloodEffect", apply)];

/// Removes all counters from all phased-in permanents and puts that many +1/+1 counters on the entering creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut removed = 0;
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if game.obj(p).phased_out {
            continue;
        }
        let total: i32 = game.obj(p).counters.iter().map(|(_, v)| (*v).max(0)).sum();
        if total > 0 {
            removed += total;
            game.obj_mut(p).counters.clear();
        }
    }
    if removed > 0 {
        add_entering_counters_by(game, cx.source.0, "+1/+1", removed, Some(cx.controller()));
    }
    Some(())
}
