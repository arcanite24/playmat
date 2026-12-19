//! Desecrator Hag: "When Desecrator Hag enters the battlefield, return to your hand the creature card in your graveyard
//! with the greatest power. If two or more cards are tied for greatest power, you choose one of them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DesecratorHag.DesecratorHagEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    // Matches XMage's initialization of greatest power to 0.
    let mut greatest = 0i32;
    let mut cards: Vec<ObjId> = Vec::new();
    for c in game.player(controller).graveyard.iter().copied() {
        if !game.has_type(c, CardType::Creature) {
            continue;
        }
        let power = game.power_toughness(c).0;
        if power > greatest {
            greatest = power;
            cards.clear();
            cards.push(c);
        } else if power == greatest {
            cards.push(c);
        }
    }
    if cards.is_empty() {
        return Some(());
    }
    let card = if cards.len() > 1 {
        let chosen = choose_cards(game, d, controller, &cards, &cards, 1, 1, "")?;
        let Some(&c) = chosen.first() else { return Some(()) };
        c
    } else {
        cards[0]
    };
    if game.obj(card).zone == Zone::Graveyard {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
