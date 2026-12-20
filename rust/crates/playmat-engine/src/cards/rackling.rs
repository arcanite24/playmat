//! Rackling: "At the beginning of each opponent's upkeep, Rackling deals X damage to that player, where X is 3 minus
//! the number of cards in their hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Rackling.RacklingEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let damage = 3 - game.player(player).hand.len() as i32;
    if damage > 0 {
        deal_damage(game, cx.source_id(), Target::Player(player), damage, false);
    }
    Some(())
}
