//! Errand-Rider of Gondor: "When Errand-Rider of Gondor enters the battlefield, draw a card. Then if you don't control
//! a legendary creature, put a card from your hand on the bottom of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ErrandRiderOfGondor.ErrandRiderOfGondorEffect", apply)];

/// draws a card, then puts a card from hand on bottom of library if you control no legendary creature
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    let has_legendary = game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out
            && o.controller == you
            && game.has_type(id, CardType::Creature)
            && game.has_supertype(id, "LEGENDARY")
    });
    if has_legendary || game.player(you).hand.is_empty() {
        return Some(());
    }
    let hand = game.player(you).hand.clone();
    let chosen = choose_cards_rounds(game, d, you, &hand, 1, 1)?;
    if let Some(&card) = chosen.first() {
        to_library(game, card, false);
    }
    Some(())
}
