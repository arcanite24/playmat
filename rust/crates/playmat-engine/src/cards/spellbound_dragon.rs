//! Spellbound Dragon: "Flying. Whenever Spellbound Dragon attacks, draw a card, then discard a card. Spellbound
//! Dragon gets +X/+0 until end of turn, where X is the discarded card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpellboundDragon.SpellboundDragonEffect", apply)];

/// Draws a card, discards a chosen card, and boosts Spellbound Dragon by +X/+0 until end of turn where X is the
/// discarded card's mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    draw(game, you, 1);
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &hand, 1, 1, &rule)?;
    let Some(card) = chosen.first().copied() else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Hand {
        return Some(());
    }
    let mv = game.obj(card).def.mana_value() as i32;
    discard_card(game, you, card);
    if cx.source_on_battlefield(game) {
        boost(game, cx.source_id(), mv, 0, Duration::EndOfTurn);
    }
    Some(())
}
