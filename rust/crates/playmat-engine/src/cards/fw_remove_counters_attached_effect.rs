//! `RemoveCountersAttachedEffect(counter, text)`: removes the specified counters from the permanent the source is
//! attached to.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RemoveCountersAttachedEffect", apply)
    .args(&["counter", "text"])];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((name, amount)) = cx.args.first().and_then(|a| counter_arg(a)) else {
        return Some(());
    };
    let Some(attached) = game.attached(cx.source_id()) else {
        return Some(());
    };
    if amount <= 0 || game.obj(attached).zone != Zone::Battlefield {
        return Some(());
    }
    let have = game.obj(attached).counter(name);
    let remove = have.min(amount);
    if remove > 0 {
        let o = game.obj_mut(attached);
        o.add_counters(name, -remove);
        o.counters.retain(|(_, k)| *k > 0);
    }
    Some(())
}
