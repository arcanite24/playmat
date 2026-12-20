//! Incriminating Impetus: "When this Aura enters, suspect enchanted creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IncriminatingImpetus.IncriminatingImpetusEffect", apply)];

/// Suspects the permanent this Aura is attached to, if it is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if let Some(att) = game.attached(cx.source_id()) {
        suspect(game, att);
    }
    Some(())
}
