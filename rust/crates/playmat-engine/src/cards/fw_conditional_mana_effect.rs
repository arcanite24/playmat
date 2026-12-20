//! `ConditionalManaEffect(effect, otherwiseEffect, condition, text)`: runs `effect` if `condition` holds, else
//! `otherwiseEffect` (Cabal Ritual with `ThresholdCondition.instance`). Mana abilities using this class are
//! handled natively by `transpile.py` or per-card mana handlers.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ConditionalManaEffect", apply).args(&[
    "effect",
    "effect",
    "one_of:ThresholdCondition.instance",
    "text",
])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let met = match cx.args.get(2).map(|s| s.trim()) {
        Some("ThresholdCondition.instance") => game.player(cx.controller()).graveyard.len() >= 7,
        _ => return Some(()),
    };
    let chosen = if met { cx.effects.first()? } else { cx.effects.get(1)? };
    cx.run(game, d, std::slice::from_ref(chosen));
    Some(())
}
