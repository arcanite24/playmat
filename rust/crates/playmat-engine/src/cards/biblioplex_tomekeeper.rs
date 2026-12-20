//! `BecomePreparedTargetEffect` (Biblioplex Tomekeeper): "Target creature becomes prepared." or "Target creature
//! becomes unprepared."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BecomePreparedTargetEffect", apply).args(&["bool"])];

/// Calls `become_prepared` when `prepared` is true, or clears the permanent's prepared copy from exile when false.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let prepared = cx.args.first().is_some_and(|a| a.trim() == "true");
    if prepared {
        become_prepared(game, target);
    } else if let Some(copy) = game.obj_mut(target).prepared_copy.take() {
        if game.obj(copy).zone == Zone::Exile {
            game.remove_from_zone(copy);
            let c = game.obj_mut(copy);
            c.zone = Zone::Outside;
            c.may_play = None;
        }
    }
    Some(())
}
