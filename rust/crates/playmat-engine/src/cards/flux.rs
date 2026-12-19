//! Flux: "Each player discards any number of cards, then draws that many cards. Draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Flux.FluxEffect", apply)];

/// Each player chooses any number of cards to discard in turn order starting with the controller, discards them, and
/// then draws that many cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let seats = game.seats();
    let rule = item_rule(game, cx.item);
    let mut chosen_per_seat: Vec<(Seat, Vec<ObjId>)> = Vec::with_capacity(seats);
    for k in 0..seats {
        let p = (controller + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            continue;
        }
        let chosen = choose_cards(game, d, p, &hand, &hand, 0, usize::MAX, &rule)?;
        if !chosen.is_empty() {
            chosen_per_seat.push((p, chosen));
        }
    }
    let mut counts: Vec<(Seat, usize)> = Vec::new();
    for (p, cards) in chosen_per_seat {
        let mut n = 0usize;
        for c in cards {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
                n += 1;
            }
        }
        if n > 0 {
            counts.push((p, n));
        }
    }
    for (p, n) in counts {
        dredge_or_draw(game, d, p, n);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
