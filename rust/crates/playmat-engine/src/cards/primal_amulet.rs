//! Primal Amulet: "Then if there are four or more charge counters on it, you may remove those counters and
//! transform it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PrimalAmulet.PrimalAmuletEffect", apply)];

/// Removes all charge counters from this permanent and transforms it if it has 4 or more and the controller agrees.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    if game.obj(src).counter("charge") <= 3 {
        return Some(());
    }
    if !choose_use(game, d, cx.controller(), "Remove all charge counters from this and transform it?")? {
        return Some(());
    }
    game.obj_mut(src).counters.retain(|(n, _)| n != "charge");
    transform(game, src);
    Some(())
}
