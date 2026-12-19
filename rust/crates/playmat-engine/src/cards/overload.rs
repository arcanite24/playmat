//! Overload: "Kicker {2}. Destroy target artifact if its mana value is 2 or less. If this spell was kicked, destroy
//! that artifact if its mana value is 5 or less instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Overload.OverloadEffect", apply)];

/// Destroys the targeted artifact if its mana value is at most 2, or at most 5 if this spell was kicked.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let mv = game.obj(target).def.mana_value();
    let limit = if cx.item.kicked { 5 } else { 2 };
    if mv <= limit {
        destroy_with(game, target, true);
    }
    Some(())
}
