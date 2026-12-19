//! Stormscale Anarch: "{2}{R}, Discard a card at random: Stormscale Anarch deals 2 damage to any target. If the
//! discarded card was multicolored, Stormscale Anarch deals 4 damage instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StormscaleAnarch.StormscaleAnarchEffect", apply)];

/// Deals 2 damage to any target, or 4 if a card discarded for the ability's cost was multicolored.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let damage = if cx.item.cost_discarded.iter().any(|&c| game.colors(c).len() > 1) { 4 } else { 2 };
    if let Some(target) = cx.target(0) {
        deal_damage(game, cx.source_id(), target, damage, false);
    }
    Some(())
}
