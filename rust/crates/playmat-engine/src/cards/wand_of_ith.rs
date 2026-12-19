//! Wand of Ith: "{3}, {T}: Target player reveals a card at random from their hand. If it's a land card, that player
//! discards it unless they pay 1 life. If it isn't a land card, the player discards it unless they pay life equal to
//! its mana value. Activate only during your turn."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("WandOfIth.WandOfIthEffect", apply)];

/// Reveals a random card from target player's hand; that player discards it unless they pay 1 life (if land) or life
/// equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let idx = if hand.len() > 1 { game.rng.next_int_bound(hand.len() as i32) as usize } else { 0 };
    let card = hand[idx];
    let src = cx.source_id();
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: cx.source.1,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    let life_to_pay =
        if game.obj(card).def.is(CardType::Land) { 1 } else { game.obj(card).def.mana_value() as i32 };
    let card_name = game.obj(card).name().to_string();
    let life_cost = CostDef::PayLifeCost { amount: life_to_pay };
    let msg = format!("Pay {life_to_pay} life to prevent discarding {card_name}?");
    let mut paid = false;
    if can_pay_cost(game, player, src, &life_cost) && choose_use(game, d, player, &msg)? {
        paid = pay_cost(game, d, player, src, &life_cost);
        if d.stopped() {
            return None;
        }
    }
    if paid {
        if log::kept(game) {
            log::inform(
                game,
                format!(
                    "{} has paid {life_to_pay} life to prevent discarding {} ({})",
                    log::player(player),
                    log::object(game, card),
                    log::object(game, src)
                ),
            );
        }
    } else if game.obj(card).zone == Zone::Hand {
        discard_card(game, player, card);
        game.discarded_cards();
    }
    Some(())
}
