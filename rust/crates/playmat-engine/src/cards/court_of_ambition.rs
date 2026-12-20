//! Court of Ambition: "At the beginning of your upkeep, each opponent loses 3 life unless they discard a card. If
//! you're the monarch, instead each opponent loses 6 life unless they discard two cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CourtOfAmbition.CourtOfAmbitionEffect", apply)];

/// Each opponent may choose to discard 1 card (2 if you're the monarch) or lose 3 (or 6) life; chosen cards are
/// discarded together after all opponents have chosen.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let discard_count: usize = if game.monarch == Some(you) { 2 } else { 1 };
    let life_loss = (discard_count * 3) as i32;
    let count_word = if discard_count == 1 { "a" } else { "two" };
    let plural = if discard_count > 1 { "s" } else { "" };
    let message = format!("Discard {count_word} card{plural}? If not you lose {life_loss} life");
    let rule = item_rule(game, cx.item);
    let mut discards: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    let n = game.seats();
    for k in 0..n {
        let p = (you + k) % n;
        if p == you || game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.len() < discard_count || !choose_use(game, d, p, &message)? {
            lose_life(game, p, life_loss);
            continue;
        }
        let chosen = choose_cards(game, d, p, &hand, &hand, discard_count, discard_count, &rule)?;
        discards.push((p, chosen));
    }
    let mut any_discarded = false;
    for (p, cards) in discards {
        for c in cards {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
                any_discarded = true;
            }
        }
    }
    if any_discarded {
        game.discarded_cards();
    }
    Some(())
}
