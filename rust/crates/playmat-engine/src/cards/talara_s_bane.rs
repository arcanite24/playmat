//! Talara's Bane: "Target opponent reveals their hand. You choose a green or white creature card from it. You gain
//! life equal to that creature card's toughness, then that player discards that card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TalarasBane.TalarasBaneEffect", apply)];

/// Reveals target opponent's hand, lets the controller choose a green or white creature card from it, gains life
/// equal to that card's toughness, then has that opponent discard it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let hand = game.player(opp).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let shown = hand.iter().copied().map(|c| (c, Zone::Hand)).collect();
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    let matching: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| {
            game.has_type(c, CardType::Creature)
                && game.colors(c).iter().any(|col| matches!(col, Color::G | Color::W))
        })
        .collect();
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &matching, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    let toughness = game.obj(card).def.toughness;
    gain_life(game, you, toughness);
    discard_card(game, opp, card);
    game.discarded_cards();
    Some(())
}
