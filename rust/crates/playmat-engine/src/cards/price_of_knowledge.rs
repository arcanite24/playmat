//! Price of Knowledge: "At the beginning of each opponent's upkeep, Price of Knowledge deals damage to that player
//! equal to the number of cards in that player's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PriceOfKnowledge.PriceOfKnowledgeEffect", apply)];

/// Deals damage to the upkeep player equal to the number of cards in their hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let player = cx.player(0).or(game.active)?;
    let n = game.player(player).hand.len() as i32;
    if n > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), n, false);
    }
    Some(())
}
