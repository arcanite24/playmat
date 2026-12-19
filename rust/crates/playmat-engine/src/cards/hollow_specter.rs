//! Hollow Specter: "Whenever Hollow Specter deals combat damage to a player, you may pay {X}. If you do, that player
//! reveals X cards from their hand and you choose one of them. That player discards that card."
//! Note: XMage's HollowSpecterEffect delegates to DiscardCardYouChooseTargetEffect(payCount), which reveals the
//! player's hand and has the controller choose `payCount` cards for that player to discard.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HollowSpecter.HollowSpecterEffect", apply)];

/// Offers to pay {X}; if paid with X > 0, reveals the target player's hand and forces them to discard X chosen cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let controller = cx.controller();
    let msg = format!("Pay {{X}} to look at {}'s hand and make them discard X cards?", log::player(target_player));
    if !choose_use(game, d, controller, &msg)? {
        return Some(());
    }
    let x = loop {
        match ask(game, d, controller, &Query::Amount { min: 0, max: i32::MAX }) {
            Answer::Int(n) if n >= 0 => break n,
            Answer::Bool(false) => return Some(()),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    if x == 0 {
        return Some(());
    }
    let cost = crate::card::ManaCost { generic: x as u32, text: format!("{{{x}}}"), ..crate::card::ManaCost::default() };
    let paid = pay_mana(game, d, controller, &cost);
    if d.stopped() {
        return None;
    }
    if !paid {
        return Some(());
    }
    let hand = game.player(target_player).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: true, cards });
        let count = (x as usize).min(hand.len());
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, controller, &hand, &hand, count, count, &rule)?;
        for c in chosen {
            discard_card(game, target_player, c);
        }
        game.discarded_cards();
    }
    Some(())
}
