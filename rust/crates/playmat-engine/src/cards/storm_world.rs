//! Storm World: "At the beginning of each player's upkeep, Storm World deals X damage to that player, where X is 4
//! minus the number of cards in their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StormWorld.StormWorldEffect", apply)];

/// Deals 4 minus the upkeep player's hand size damage to that player if positive.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    if game.player(player).lost {
        return Some(());
    }
    let damage = 4 - game.player(player).hand.len() as i32;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), damage, false);
    }
    Some(())
}
