//! Rock Hydra: "For each 1 damage that would be dealt to Rock Hydra, if it has a +1/+1 counter on it, remove a
//! +1/+1 counter from it and prevent that 1 damage."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "RockHydra.RockHydraEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target == Some(cx.source) && ev.amount > 0 && game.obj(cx.source).counter("+1/+1") > 0
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let counters = game.obj(cx.source).counter("+1/+1");
    let remove = ev.amount.min(counters).max(0);
    if remove > 0 {
        let ob = game.obj_mut(cx.source);
        ob.add_counters("+1/+1", -remove);
        ob.counters.retain(|(_, n)| *n > 0);
        if ev.preventable {
            cx.prevent(ev, remove);
        }
    }
    false
}
