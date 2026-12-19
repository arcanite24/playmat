//! Dark Suspicions: "At the beginning of each opponent's upkeep, that player loses X life, where X is the number of
//! cards in that player's hand minus the number of cards in your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DarkSuspicions.DarkSuspicionsEffect", apply)];

/// Has the upkeep opponent lose life equal to the excess cards in their hand over yours.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0).or(game.active) else { return Some(()) };
    let diff = game.player(opp).hand.len() as i32 - game.player(you).hand.len() as i32;
    if diff > 0 {
        lose_life(game, opp, diff);
    }
    Some(())
}
