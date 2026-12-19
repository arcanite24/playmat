//! Supreme Leader Snoke: "+1: Put a loyalty counter on Supreme Leader Snoke for each life lost by all opponents
//! from noncombat sources this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SupremeLeaderSnoke.SupremeLeaderSnokeCounterEffect", apply)];

/// Puts one loyalty counter on Supreme Leader Snoke for each life lost by opponents from noncombat sources this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let amount: i32 = (0..game.seats())
        .filter(|&p| p != you && !game.player(p).lost)
        .map(|p| (game.player(p).life_lost - game.player(p).life_lost_combat).max(0))
        .sum();
    if amount > 0 {
        add_counters_by(game, cx.source_id(), "loyalty", amount, Some(you));
    }
    Some(())
}
