//! Phosphorescent Feast: "Chroma - Reveal any number of cards in your hand. You gain 2 life for each green mana
//! symbol in those cards' mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhosphorescentFeast.PhosphorescentFeastEffect", apply)];

/// Lets the controller choose and reveal any number of cards in their hand, then gains 2 life for each green mana
/// symbol in those cards' mana costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &hand, 0, usize::MAX, "card in your hand")?;
    if !chosen.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let revealed = chosen.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: revealed,
        });
    }
    let chroma: u32 = chosen.iter().map(|&c| game.obj(c).def.cost.colored[4]).sum();
    if chroma > 0 {
        gain_life(game, you, (chroma * 2) as i32);
    }
    Some(())
}
