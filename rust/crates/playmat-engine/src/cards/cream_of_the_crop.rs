//! Cream of the Crop: "Whenever a creature you control enters, you may look at the top X cards of your library, where
//! X is that creature's power. If you do, put one of those cards on top of your library and the rest on the bottom of
//! your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CreamOfTheCrop.CreamOfTheCropEffect", apply)];

/// Looks at the top X cards of your library (X = entering creature's power), puts one on top and the rest on bottom
/// in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(perm) = cx.obj(0) else { return Some(()) };
    let power = game.power_toughness(perm).0;
    if power <= 0 {
        return Some(());
    }
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(power as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &cards, &cards, 1, 1, "card to put on top of your library")?;
    if let Some(&top_card) = chosen.first() {
        cards.retain(|c| *c != top_card);
        to_library(game, top_card, true);
    }
    if !put_cards(game, d, you, &cards, crate::card::PutCards::BottomAny) {
        return None;
    }
    Some(())
}
