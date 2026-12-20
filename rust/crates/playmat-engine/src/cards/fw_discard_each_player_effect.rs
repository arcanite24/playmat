//! `DiscardEachPlayerEffect(amount, randomDiscard[, targetController])`: each matching player discards `amount` cards,
//! either at random or choosing simultaneously before discarding (Burning Inquiry, Noggle Ransacker).

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("DiscardEachPlayerEffect", apply).args(&["int_or_amount", "bool", "text"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.arg_int(0).or_else(|| cx.arg_amount(game, 0)).unwrap_or(1).max(0) as usize;
    let random = cx.args.get(1).is_some_and(|s| s == "true");
    let who = cx.args.get(2).map(|s| s.as_str()).unwrap_or("TargetController.ANY");

    let players: Vec<Seat> = (0..game.seats())
        .map(|k| (you + k) % game.seats())
        .filter(|&p| {
            !game.player(p).lost
                && match who {
                    "TargetController.OPPONENT" | "TargetController.NOT_YOU" => p != you,
                    _ => true,
                }
        })
        .collect();

    if random {
        for p in players {
            if amount > 0 {
                discard_at_random(game, p, amount as i32);
            }
        }
        return Some(());
    }

    // Choose all cards first, then discard simultaneously.
    let mut chosen_all: Vec<(Seat, ObjId)> = Vec::new();
    for p in players {
        let hand = game.player(p).hand.clone();
        let m = amount.min(hand.len());
        if m == 0 {
            continue;
        }
        let chosen = choose_cards(game, d, p, &hand, &hand, m, m, "discard")?;
        for c in chosen {
            chosen_all.push((p, c));
        }
    }
    let discarded = !chosen_all.is_empty();
    for (p, c) in chosen_all {
        discard_card(game, p, c);
    }
    if discarded {
        game.discarded_cards();
    }
    Some(())
}
