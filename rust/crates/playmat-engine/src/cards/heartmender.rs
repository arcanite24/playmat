//! Heartmender: "At the beginning of your upkeep, remove a -1/-1 counter from each creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Heartmender.HeartmenderEffect", apply)];

/// Removes one -1/-1 counter from each active creature you control that has at least one.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    for p in game.battlefield.iter().copied().collect::<Vec<_>>() {
        if !game.obj(p).phased_out
            && game.obj(p).controller == controller
            && game.has_type(p, CardType::Creature)
            && game.obj(p).counter("-1/-1") >= 1
        {
            let ob = game.obj_mut(p);
            ob.add_counters("-1/-1", -1);
            ob.counters.retain(|(_, k)| *k > 0);
        }
    }
    Some(())
}
