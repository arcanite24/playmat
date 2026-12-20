//! Hypergenesis: "Starting with you, each player may put an artifact, creature, enchantment, or land card from their
//! hand onto the battlefield. Repeat this process until no one puts a card onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Hypergenesis.HypergenesisEffect", apply)];

/// Cycles through players starting with the controller, letting each put a permanent card from hand onto the
/// battlefield until a full round passes with no card put onto the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    if seats == 0 {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let mut current = controller;
    let mut first_inactive: Option<Seat> = None;
    while !game.player(controller).lost {
        if !game.player(current).lost {
            if first_inactive.is_none() {
                first_inactive = Some(current);
            }
            let hand = game.player(current).hand.clone();
            let possible: Vec<ObjId> = hand
                .iter()
                .copied()
                .filter(|&c| {
                    let def = &game.obj(c).def;
                    def.is(crate::card::CardType::Artifact)
                        || def.is(crate::card::CardType::Creature)
                        || def.is(crate::card::CardType::Enchantment)
                        || def.is(crate::card::CardType::Land)
                })
                .collect();
            if !possible.is_empty() && choose_use(game, d, current, "Put card from your hand to play?")? {
                let chosen = choose_cards(game, d, current, &hand, &possible, 1, 1, &rule)?;
                if let Some(&card) = chosen.first() {
                    if !put_cards(game, d, current, &[card], crate::card::PutCards::Battlefield) {
                        return None;
                    }
                    first_inactive = None;
                }
            }
        }
        current = (current + 1) % seats;
        if first_inactive == Some(current) {
            break;
        }
    }
    Some(())
}
