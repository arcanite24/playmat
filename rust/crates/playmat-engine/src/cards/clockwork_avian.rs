//! Clockwork Avian: "{X}, {T}: Put up to X +1/+0 counters on Clockwork Avian. This ability can't cause the total
//! number of +1/+0 counters on Clockwork Avian to be greater than four. Activate only during your upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ClockworkAvian.ClockworkAvianEffect", apply)];

/// Lets the controller choose 0..=min(4 - current, X) +1/+0 counters to put on Clockwork Avian, capped at 4 total.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let controller = cx.controller();
    let current = game.obj(src).counter("+1/+0");
    let max_counters = (4 - current).min(cx.item.x);
    if max_counters < 1 {
        return Some(());
    }
    let q = Query::Amount { min: 0, max: max_counters };
    let to_add = loop {
        match ask(game, d, controller, &q) {
            Answer::Int(n) if (0..=max_counters).contains(&n) => break n,
            Answer::Bool(false) => break 0,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if to_add > 0 {
        let room = (4 - game.obj(src).counter("+1/+0")).max(0);
        if room > 0 {
            let n = counters_to_add(game, src, "+1/+0", to_add, Some(controller), true).min(room);
            if n > 0 {
                game.obj_mut(src).add_counters("+1/+0", n);
                counters_put_triggers(game, src, "+1/+0", n, Some(controller));
            }
        }
    }
    Some(())
}
