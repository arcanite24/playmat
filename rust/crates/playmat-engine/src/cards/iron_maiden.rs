//! Iron Maiden: "At the beginning of each opponent's upkeep, Iron Maiden deals X damage to that player, where X is
//! the number of cards in their hand minus 4."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IronMaiden.IronMaidenEffect", apply)];

/// Deals damage to the upkeep player equal to the number of cards in their hand minus 4 (if positive).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0).or(game.active) else { return Some(()) };
    let amount = game.player(p).hand.len() as i32 - 4;
    if amount > 0 {
        deal_damage(game, cx.source_id(), Target::Player(p), amount, false);
    }
    Some(())
}
