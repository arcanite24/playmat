//! Balancing Act: "Each player chooses a number of permanents they control equal to the number of permanents controlled
//! by the player who controls the fewest, then sacrifices the rest."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("BalancingAct.BalancingActSacrificeEffect", apply),
    Handler::effect("BalancingAct.BalancingActDiscardEffect", discard_effect),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let seats: Vec<Seat> = (0..n).map(|k| (you + k) % n).filter(|&s| !game.player(s).lost).collect();
    let min_perm = seats
        .iter()
        .map(|&p| game.battlefield.iter().filter(|&&o| game.obj(o).controller == p).count())
        .min()
        .unwrap_or(0);
    let mut to_sacrifice = Vec::new();
    for &p in &seats {
        let perms: Vec<ObjId> =
            game.battlefield.iter().copied().filter(|&o| game.obj(o).controller == p).collect();
        let mut to_keep = Vec::new();
        if min_perm > 0 {
            if perms.len() < min_perm {
                to_keep.extend(perms.iter().copied());
            } else {
                let chosen = choose_cards_rounds_rule(game, d, p, &perms, min_perm, min_perm, "sacrifice")?;
                to_keep.extend(chosen);
                for &perm in &perms {
                    if to_keep.len() >= min_perm {
                        break;
                    }
                    if !to_keep.contains(&perm) {
                        to_keep.push(perm);
                    }
                }
            }
        }
        for perm in perms {
            if !to_keep.contains(&perm) {
                to_sacrifice.push(perm);
            }
        }
    }
    for perm in to_sacrifice {
        if game.obj(perm).zone == Zone::Battlefield {
            sacrifice(game, perm);
        }
    }
    Some(())
}

fn discard_effect(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let seats: Vec<Seat> = (0..n).map(|k| (you + k) % n).filter(|&s| !game.player(s).lost).collect();
    let min_hand = seats.iter().map(|&p| game.player(p).hand.len()).min().unwrap_or(0);
    let mut to_discard: Vec<(Seat, Vec<ObjId>)> = Vec::new();
    for &p in &seats {
        let hand = game.player(p).hand.clone();
        let mut to_keep = Vec::new();
        if min_hand > 0 {
            if hand.len() < min_hand {
                to_keep.extend(hand.iter().copied());
            } else {
                let chosen = choose_cards_rounds_rule(game, d, p, &hand, min_hand, min_hand, "discard")?;
                to_keep.extend(chosen);
                for &c in &hand {
                    if to_keep.len() >= min_hand {
                        break;
                    }
                    if !to_keep.contains(&c) {
                        to_keep.push(c);
                    }
                }
            }
        }
        let rest: Vec<ObjId> = hand.into_iter().filter(|c| !to_keep.contains(c)).collect();
        to_discard.push((p, rest));
    }
    for (p, cards) in to_discard {
        for c in cards {
            if game.obj(c).zone == Zone::Hand && game.obj(c).owner == p {
                game.move_to(c, Zone::Graveyard);
            }
        }
    }
    Some(())
}
