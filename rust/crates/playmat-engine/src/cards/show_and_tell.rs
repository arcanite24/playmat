//! Show and Tell: "Each player may put an artifact, creature, enchantment, or land card from their hand onto the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShowAndTell.ShowAndTellEffect", apply)];

/// Asks each player in turn order starting with the controller to choose an artifact, creature, enchantment, or land
/// card from their hand, then puts all chosen cards onto the battlefield under their owners' control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut chosen_cards: Vec<ObjId> = Vec::new();
    for i in 0..seats {
        let player = (you + i) % seats;
        if game.player(player).lost {
            continue;
        }
        let msg = "Put an artifact, creature, enchantment, or land card from hand onto the battlefield?";
        if !choose_use(game, d, player, msg)? {
            continue;
        }
        let hand = game.player(player).hand.clone();
        let eligible: Vec<ObjId> = hand
            .iter()
            .copied()
            .filter(|&c| {
                game.has_type(c, CardType::Artifact)
                    || game.has_type(c, CardType::Creature)
                    || game.has_type(c, CardType::Enchantment)
                    || game.has_type(c, CardType::Land)
            })
            .collect();
        if eligible.is_empty() {
            continue;
        }
        let picked = choose_cards(
            game,
            d,
            player,
            &hand,
            &eligible,
            1,
            1,
            "artifact, creature, enchantment, or land card",
        )?;
        if let Some(&card) = picked.first() {
            if !chosen_cards.contains(&card) {
                chosen_cards.push(card);
            }
        }
    }
    for card in chosen_cards {
        if game.obj(card).zone == Zone::Hand {
            let owner = game.obj(card).owner;
            put_onto_battlefield(game, d, card, owner);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
