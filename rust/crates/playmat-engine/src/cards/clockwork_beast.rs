//! Clockwork Beast: "Clockwork Beast enters the battlefield with seven +1/+0 counters on it. At end of combat, if
//! Clockwork Beast attacked or blocked this combat, remove a +1/+0 counter from it. {X}, {T}: Put up to X +1/+0
//! counters on Clockwork Beast. This ability can't cause the total number of +1/+0 counters on Clockwork Beast to
//! be greater than seven. Activate only during your upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ClockworkBeast.ClockworkBeastEffect", apply)];

/// Lets the controller put up to X +1/+0 counters on the source, capped so the total never exceeds seven.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let room = (7 - game.obj(src).counter("+1/+0")).max(0);
    let max_counters = room.min(cx.item.x.max(0));
    if max_counters < 1 {
        return Some(());
    }
    let to_add = loop {
        match ask(game, d, you, &Query::Amount { min: 0, max: max_counters }) {
            Answer::Int(n) if (0..=max_counters).contains(&n) => break n,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if to_add > 0 {
        let n = counters_to_add(game, src, "+1/+0", to_add, Some(you), true).min(room);
        if n > 0 {
            game.obj_mut(src).add_counters("+1/+0", n);
            counters_put_triggers(game, src, "+1/+0", n, Some(you));
        }
    }
    Some(())
}
