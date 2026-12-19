//! Land's Edge: "Discard a card: If the discarded card was a land card, Land's Edge deals 2 damage to target player or
//! planeswalker. Any player may activate this ability."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LandsEdge.LandsEdgeEffect", apply)];

/// Deals 2 damage to the targeted player or planeswalker if the single card discarded to pay the cost was a land.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.item.cost_discarded.len() == 1 && game.has_type(cx.item.cost_discarded[0], CardType::Land) {
        if let Some(target) = cx.target(0) {
            deal_damage(game, cx.source_id(), target, 2, false);
        }
    }
    Some(())
}
