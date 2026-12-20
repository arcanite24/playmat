//! Sorin Markov: "-3: Target opponent's life total becomes 10."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SorinMarkov.SorinMarkovEffect", apply)];

/// Sets the target opponent's life total to 10.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(player) = cx.player(0) {
        super::set_player_life_source_effect::set_life(game, player, 10);
    }
    Some(())
}
