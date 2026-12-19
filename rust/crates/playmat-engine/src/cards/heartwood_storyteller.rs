//! Heartwood Storyteller: "Whenever a player casts a noncreature spell, each of that player's opponents may draw a
//! card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HeartwoodStoryteller.HeartwoodStorytellerEffect", apply)];

/// Asks each opponent of the spell's caster whether they want to draw a card, drawing one if they accept.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let caster = cx.player(0).unwrap_or_else(|| cx.controller());
    for opp in game.opponents_of(caster) {
        if !game.player(opp).lost && choose_use(game, d, opp, "Draw a card?")? {
            dredge_or_draw(game, d, opp, 1);
        }
    }
    Some(())
}
