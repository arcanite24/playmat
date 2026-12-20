//! Archfiend of Despair: "At the beginning of each end step, each opponent loses life equal to the life that player
//! lost this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ArchfiendOfDespair.ArchfiendOfDespairEffect", apply)];

/// Each living opponent loses life equal to the amount of life they already lost this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let opponents = game.opponents_of(cx.controller());
    for opp in opponents {
        let life_lost = game.player(opp).life_lost;
        if life_lost > 0 {
            lose_life(game, opp, life_lost);
        }
    }
    Some(())
}
