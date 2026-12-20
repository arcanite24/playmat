//! Jin-Gitaxias // The Great Synthesis: Chapter III: "You may cast any number of spells from your hand without paying
//! their mana costs. Exile The Great Synthesis, then return it to the battlefield (front face up)."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("JinGitaxias.TheGreatSynthesisCastEffect", apply)];

/// `CardUtil.castMultipleWithAttributeForFree(controller, source, game, controller.getHand(), StaticFilters.FILTER_CARD)`.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards = game.player(you).hand.clone();
    super::etali_primal_storm::cast_multiple_for_free(game, d, cx, you, cards)
}
