//! Carry Away: "When Carry Away enters, unattach enchanted Equipment."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CarryAway.CarryAwayEffect", apply)];

/// Unattaches the Equipment this Aura is enchanting from whatever permanent it is attached to.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(equipment) = game.attached(cx.source_id()) else { return Some(()) };
    if game.attached(equipment).is_some() {
        game.obj_mut(equipment).attached_to = None;
    }
    Some(())
}
