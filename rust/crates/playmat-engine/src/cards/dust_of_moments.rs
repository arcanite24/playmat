//! Dust of Moments: "Choose one -
//! - Remove two time counters from each permanent and each suspended card.
//! - Put two time counters on each permanent with a time counter on it and each suspended card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DustOfMoments.DustOfMomentsEffect", apply).args(&["bool"])];

/// Removes two time counters from each permanent and suspended card, or puts two time counters on each permanent
/// with a time counter on it and each suspended card.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let remove = cx.args.first().is_some_and(|a| a.trim() == "true");
    let you = cx.controller();
    let permanents: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for p in permanents {
        if remove {
            let n = game.obj(p).counter("time").min(2);
            if n > 0 {
                let o = game.obj_mut(p);
                o.add_counters("time", -n);
                o.counters.retain(|(_, k)| *k > 0);
                if game.obj(p).counter("time") == 0 {
                    time_counter_removed_trigger(game, p);
                }
            }
        } else if game.obj(p).counter("time") > 0 {
            put_counters(game, p, "time", 2, you);
        }
    }
    let suspended: Vec<ObjId> = game.exile.iter().copied().filter(|c| game.obj(*c).suspended).collect();
    for c in suspended {
        if remove {
            let n = game.obj(c).counter("time").min(2);
            if n > 0 {
                let o = game.obj_mut(c);
                o.add_counters("time", -n);
                o.counters.retain(|(_, k)| *k > 0);
                if game.obj(c).zone == Zone::Exile && game.obj(c).suspended && game.obj(c).counter("time") == 0 {
                    let fired = game.triggers([c], |_, _, _, t| matches!(t, Trigger::SuspendLastCounter));
                    game.pending.extend(fired);
                }
            }
        } else {
            game.obj_mut(c).add_counters("time", 2);
        }
    }
    Some(())
}
