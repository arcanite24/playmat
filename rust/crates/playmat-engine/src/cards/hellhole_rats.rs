//! Hellhole Rats: "When Hellhole Rats enters the battlefield, target player discards a card. Hellhole Rats deals
//! damage to that player equal to that card's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HellholeRats.HellholeRatsEffect", apply)];

/// Target player discards a card, then this permanent deals damage to that player equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else {
        return Some(());
    };
    let hand = game.player(target).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, target, &hand, &hand, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        discard_card(game, target, card);
        let mv = game.obj(card).def.mana_value() as i32;
        deal_damage(game, cx.source_id(), Target::Player(target), mv, false);
    }
    Some(())
}
