//! Jhoira's Timebug: "{T}: Choose target permanent you control or suspended card you own. If that permanent or card
//! has a time counter on it, you may remove a time counter from it or put another time counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JhoirasTimebug.JhoirasTimebugEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone == Zone::Battlefield {
        if game.obj(target).counter("time") > 0 {
            if choose_use(game, d, you, "Add a time counter? (Otherwise remove one)")? {
                put_counters(game, target, "time", 1, you);
            } else {
                let o = game.obj_mut(target);
                o.add_counters("time", -1);
                o.counters.retain(|(_, k)| *k > 0);
                if game.obj(target).counter("time") == 0 {
                    time_counter_removed_trigger(game, target);
                }
            }
        }
    } else if game.obj(target).zone == Zone::Exile {
        if choose_use(game, d, you, "Add a time counter? (Otherwise remove one)")? {
            game.obj_mut(target).add_counters("time", 1);
        } else if game.obj(target).counter("time") > 0 {
            let o = game.obj_mut(target);
            o.add_counters("time", -1);
            o.counters.retain(|(_, k)| *k > 0);
            if game.obj(target).zone == Zone::Exile
                && game.obj(target).suspended
                && game.obj(target).counter("time") == 0
            {
                let fired = game.triggers([target], |_, _, _, t| matches!(t, Trigger::SuspendLastCounter));
                game.pending.extend(fired);
            }
        }
    }
    Some(())
}
