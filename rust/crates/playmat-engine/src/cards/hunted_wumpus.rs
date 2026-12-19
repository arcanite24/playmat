//! Hunted Wumpus: "When Hunted Wumpus enters, each other player may put a creature card from their hand onto the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HuntedWumpus.HuntedWumpusEffect", apply)];

/// In turn order, each opponent may put a creature card from their hand onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let rule = item_rule(game, cx.item);
    for k in 1..game.seats() {
        let p = (controller + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if !choose_use(game, d, p, "Put a card from your hand onto the battlefield?")? {
            continue;
        }
        let hand = game.player(p).hand.clone();
        let possible: Vec<ObjId> =
            hand.iter().copied().filter(|&c| game.has_type(c, crate::card::CardType::Creature)).collect();
        if possible.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &hand, &possible, 1, 1, &rule)?;
        if let Some(&card) = chosen.first() {
            if !put_cards(game, d, p, &[card], crate::card::PutCards::Battlefield) {
                return None;
            }
        }
    }
    Some(())
}
