//! Lim-Dul's Paladin: "At the beginning of your upkeep, you may discard a card. If you don't, sacrifice Lim-Dul's
//! Paladin and draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LimDulsPaladin.LimDulsPaladinEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let mut paid = false;
    if !hand.is_empty() && choose_use(game, d, you, "Discard a card?")? {
        let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, "card to discard")?;
        if let Some(&c) = chosen.first() {
            discard_card(game, you, c);
            paid = true;
        }
    }
    if !paid {
        sacrifice(game, cx.source_id());
        if !cx.source_on_battlefield(game) {
            draw(game, you, 1);
        }
    }
    Some(())
}
