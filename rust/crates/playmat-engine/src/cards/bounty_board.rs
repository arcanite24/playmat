//! Bounty Board: "Whenever a creature with a bounty counter on it dies, each of its controller's opponents
//! draws a card and gains 2 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BountyBoard.BountyBoardEffect", apply)];

/// Each opponent of the dying creature's controller draws a card and gains 2 life.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((_, died_controller)) = cx.item.died else {
        return Some(());
    };
    for opp in game.opponents_of(died_controller) {
        draw(game, opp, 1);
        gain_life(game, opp, 2);
    }
    Some(())
}
