//! Belbe, Corrupted Observer: "At the beginning of each player's postcombat main phase, that player adds {C}{C} for
//! each of your opponents who lost life this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BelbeCorruptedObserver.BelbeCorruptedObserverEffect", apply)];

/// Adds {C}{C} to the active player's mana pool for each of Belbe's controller's opponents who lost life this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(active) = cx.player(0).or(game.active) else { return Some(()) };
    let you = cx.controller();
    let count = game.opponents_of(you).into_iter().filter(|&opp| game.player(opp).life_lost > 0).count();
    if count > 0 {
        game.player_mut(active).mana_pool.colorless += 2 * count as u32;
    }
    Some(())
}
