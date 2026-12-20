//! Azra Bladeseeker: "When this creature enters, each player on your team may discard a card, then each player who
//! discarded a card this way draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AzraBladeseeker.AzraBladeseekerEffect", apply)];

/// Each living player on your team with a card in hand may choose one to discard; then each who discarded draws one.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut chosen: Vec<(Seat, ObjId)> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost || !game.is_ally(you, p) {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        if !choose_use(game, d, p, "Discard a card?")? {
            continue;
        }
        if let Some(&card) = choose_cards(game, d, p, &hand, &hand, 1, 1, "card to discard")?.first() {
            chosen.push((p, card));
        }
    }
    for (p, card) in chosen {
        if game.player(p).hand.contains(&card) {
            discard_card(game, p, card);
            game.discarded_cards();
            if game.obj(card).zone != Zone::Hand {
                draw(game, p, 1);
            }
        }
    }
    Some(())
}
