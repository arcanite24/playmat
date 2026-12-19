//! Feral Appetite: "{1}{G}: Exile target card from a graveyard. If a creature card is exiled this way, create a 1/1
//! black and green Pest creature token with \"When this token dies, you gain 1 life.\""

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("FeralAppetite.FeralAppetiteEffect", apply).tokens(&["PestBlackGreenDiesToken"])];

/// Exiles the target card from a graveyard; if it was a creature card, creates a 1/1 black and green Pest token.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else { return Some(()) };
    let is_creature = game.has_type(card, CardType::Creature);
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile && is_creature {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, 1);
        }
    }
    Some(())
}
