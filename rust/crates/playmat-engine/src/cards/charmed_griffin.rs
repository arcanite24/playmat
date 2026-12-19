//! Charmed Griffin: "When this creature enters, each other player may put an artifact or enchantment card from their
//! hand onto the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CharmedGriffin.CharmedGriffinEffect", apply)];

/// Asks each other player in turn order whether to put an artifact or enchantment card from their hand onto the
/// battlefield, then puts all chosen cards onto the battlefield (rule 101.4).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let mut to_battlefield: Vec<(ObjId, Seat)> = Vec::new();

    for offset in 1..seats {
        let player = (controller + offset) % seats;
        if game.player(player).lost {
            continue;
        }
        let hand = game.player(player).hand.clone();
        let possible: Vec<ObjId> = hand
            .iter()
            .copied()
            .filter(|&c| game.has_type(c, CardType::Artifact) || game.has_type(c, CardType::Enchantment))
            .collect();
        if possible.is_empty() {
            continue;
        }
        if !choose_use(game, d, player, "Put an artifact or enchantment card from your hand onto the battlefield?")? {
            continue;
        }
        let chosen = choose_cards(game, d, player, &hand, &possible, 1, 1, "put onto the battlefield")?;
        if let Some(&card) = chosen.first() {
            to_battlefield.push((card, player));
        }
    }

    for (card, owner) in to_battlefield {
        if game.obj(card).zone == Zone::Hand {
            enter_battlefield(game, d, card, owner, false);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
