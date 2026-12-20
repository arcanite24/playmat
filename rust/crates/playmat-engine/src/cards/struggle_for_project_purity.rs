//! Struggle for Project Purity: "Brotherhood - At the beginning of your upkeep, each opponent draws a card. You draw a
//! card for each card drawn this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StruggleForProjectPurity.StruggleForProjectDrawEffect", apply)];

/// Each opponent draws a card, then the controller draws a card for each card actually drawn that way.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut drawn = 0usize;
    for opp in game.opponents_of(you) {
        let before = game.player(opp).drawn;
        draw(game, opp, 1);
        drawn += game.player(opp).drawn.saturating_sub(before) as usize;
    }
    if drawn > 0 {
        draw(game, you, drawn);
    }
    Some(())
}
