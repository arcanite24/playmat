//! Glacian, Powerstone Engineer: "{T}, Tap X untapped artifacts you control: Look at the top X cards of your library.
//! Put one of those cards into your hand and the rest into your graveyard."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GlacianPowerstoneEngineer.GlacianPowerstoneEngineerEffect", apply)];

/// Looks at the top X cards of your library, puts one into your hand, and puts the rest into your graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let x = cx.item.x.max(0) as usize;
    if x < 1 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(x).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &cards, &cards, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        game.move_to(card, Zone::Hand);
    }
    for c in cards {
        if !chosen.contains(&c) && game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
