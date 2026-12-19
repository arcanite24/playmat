//! Entropic Battlecruiser: "Whenever this Spacecraft attacks, each opponent discards a card. Each opponent who doesn't
//! loses 3 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EntropicBattlecruiser.EntropicBattlecruiserEffect", apply)];

/// Matches `DiscardEachPlayerEffect.doDiscard(game, source, TargetController.OPPONENT, 1)`: each opponent chooses a
/// card to discard if they have one, all chosen cards are discarded together, then each opponent who discarded no
/// cards loses 3 life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut chosen_by_seat: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for k in 1..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        if hand.is_empty() {
            chosen_by_seat.push((p, Vec::new()));
            continue;
        }
        let picked = choose_cards(game, d, p, &hand, &hand, 1, 1, "discard")?;
        chosen_by_seat.push((p, picked));
    }
    let mut any_discarded = false;
    let mut empty_seats: Vec<Seat> = Vec::new();
    for (p, cards) in chosen_by_seat {
        let mut did_discard = false;
        for c in cards {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
                did_discard = true;
                any_discarded = true;
            }
        }
        if !did_discard {
            empty_seats.push(p);
        }
    }
    if any_discarded {
        game.discarded_cards();
    }
    for p in empty_seats {
        lose_life_by(game, p, 3, Some(cx.source_id()), false);
    }
    Some(())
}
