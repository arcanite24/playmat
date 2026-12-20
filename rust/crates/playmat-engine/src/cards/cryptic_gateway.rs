//! Cryptic Gateway: "Tap two untapped creatures you control: You may put a creature card from your hand that shares
//! a creature type with each creature tapped this way onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CrypticGateway.CrypticGatewayEffect", apply)];

/// Uses the creatures tapped to pay the cost (`tapped_for_cost`); asks whether to put a creature card sharing a
/// creature type with each of them from hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let tapped = cx.item.tapped_for_cost.clone();
    if tapped.is_empty() {
        return Some(());
    }
    let you = cx.controller();
    if !choose_use(game, d, you, "Put a card from your hand onto the battlefield?")? {
        return Some(());
    }
    let hand = game.player(you).hand.clone();
    let share = super::invasion_of_new_capenna::share_creature_types;
    let possible: Vec<ObjId> = hand
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Creature) && tapped.iter().all(|&perm| share(game, perm, c)))
        .collect();
    if possible.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &possible, 1, 1, &rule)?;
    if let Some(&card) = chosen.first() {
        if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    Some(())
}
