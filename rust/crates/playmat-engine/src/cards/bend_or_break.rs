//! Bend or Break: "Each player separates all nontoken lands they control into two piles. For each player, one of
//! their piles is chosen by one of their opponents of their choice. Destroy all lands in the chosen piles. Tap all
//! lands in the other piles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BendOrBreak.BendOrBreakEffect", apply)];

/// Matches XMage's BendOrBreakEffect: each player splits all lands they control into two piles, chooses an opponent
/// to pick one pile, then chosen piles are destroyed (regeneration allowed? Java calls destroy(..., false)) and the
/// other piles are tapped.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut order = Vec::with_capacity(game.seats());
    for i in 0..game.seats() {
        let s = (you + i) % game.seats();
        if !game.player(s).lost {
            order.push(s);
        }
    }
    let mut piles: Vec<(Seat, Vec<ObjId>, Vec<ObjId>)> = Vec::new();
    for seat in &order {
        let all: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&p| {
                !game.obj(p).phased_out && game.obj(p).controller == *seat && game.has_type(p, CardType::Land)
            })
            .collect();
        if all.is_empty() {
            continue;
        }
        let rule = "lands you control to assign to the first pile (lands not chosen will be assigned to the second pile)";
        let chosen = choose_cards(game, d, *seat, &all, &all, 0, usize::MAX, rule)?;
        let (first, second): (Vec<ObjId>, Vec<ObjId>) = all.into_iter().partition(|id| chosen.contains(id));
        if log::kept(game) {
            let names = |game: &Game, ids: &[ObjId]| {
                ids.iter().map(|id| log::object(game, *id)).collect::<Vec<_>>().join(", ")
            };
            let first_s = names(game, &first);
            let second_s = names(game, &second);
            log::inform(game, format!("First pile of {}: {}", log::player(*seat), first_s));
            log::inform(game, format!("Second pile of {}: {}", log::player(*seat), second_s));
        }
        piles.push((*seat, first, second));
    }
    let mut to_destroy = Vec::new();
    let mut to_tap = Vec::new();
    for (seat, first, second) in piles {
        let opponents = game.opponents_of(seat);
        if opponents.is_empty() {
            continue;
        }
        let q = Query::Target {
            players: opponents.clone(),
            objs: Vec::new(),
            required: true,
        };
        let chosen_opp = loop {
            match ask(game, d, seat, &q) {
                Answer::Player(p) if opponents.contains(&p) => break p,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if log::kept(game) {
            let line = format!("{} chose {} to choose their pile", log::player(seat), log::player(chosen_opp));
            log::inform(game, line);
        }
        let msg = format!("Piles of {}", log::player(seat));
        let destroy_first = choose_use(game, d, chosen_opp, &msg)?;
        if destroy_first {
            if log::kept(game) {
                log::inform(game, format!("{} will have their first pile destroyed", log::player(seat)));
            }
            to_destroy.push(first);
            to_tap.push(second);
        } else {
            if log::kept(game) {
                log::inform(game, format!("{} will have their second pile destroyed", log::player(seat)));
            }
            to_destroy.push(second);
            to_tap.push(first);
        }
    }
    for (destroy_pile, tap_pile) in to_destroy.into_iter().zip(to_tap) {
        for p in destroy_pile {
            if game.obj(p).zone == Zone::Battlefield {
                destroy_with(game, p, false);
            }
        }
        for p in tap_pile {
            if game.obj(p).zone == Zone::Battlefield {
                tap(game, p);
            }
        }
    }
    Some(())
}
