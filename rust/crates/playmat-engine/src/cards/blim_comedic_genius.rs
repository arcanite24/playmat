//! Blim, Comedic Genius: "Whenever Blim, Comedic Genius deals combat damage to a player, that player gains control of
//! target permanent you control. Then each player loses life and discards cards equal to the number of permanents they
//! control but don't own."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BlimComedicGenius.BlimComedicGeniusEffect", apply)];

/// Gives control of the targeted permanent you control to the damaged player (duration forever), then for each living
/// player in turn order starting with you, they lose life equal to the number of permanents they control but don't own,
/// and finally each such player chooses cards to discard simultaneously.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    // Note: when a trigger declares a target, choose_targets_of_modes may overwrite the trigger's target pointer.
    let damaged = cx.player(0).or_else(|| cx.player(1)).or_else(|| {
        let opps = game.opponents_of(you);
        if opps.len() == 1 {
            Some(opps[0])
        } else {
            None
        }
    });
    let perm = cx.obj(0).or_else(|| cx.obj(1));
    if let (Some(opp), Some(target)) = (damaged, perm) {
        if game.obj(target).zone == Zone::Battlefield {
            let zcc = game.obj(target).zcc;
            let now = game.obj(target).controller;
            game.control_changes.push(crate::state::ControlChange {
                target,
                zcc,
                to: opp,
                before: now,
                until: crate::state::ControlUntil::Forever,
            });
            if now != opp {
                set_controller(game, target, opp);
            }
            refresh_control(game);
        }
    }
    let mut discards: Vec<(Seat, usize)> = Vec::new();
    for i in 0..game.seats() {
        let seat = (you + i) % game.seats();
        if game.player(seat).lost {
            continue;
        }
        let count = game
            .battlefield
            .iter()
            .filter(|&&p| {
                !game.obj(p).phased_out && game.obj(p).controller == seat && game.obj(p).owner != seat
            })
            .count();
        if count > 0 {
            lose_life(game, seat, count as i32);
            discards.push((seat, count));
        }
    }
    let mut chosen_all = Vec::new();
    for (seat, n) in discards {
        let hand = game.player(seat).hand.clone();
        let m = n.min(hand.len());
        if m == 0 {
            continue;
        }
        let chosen = choose_cards(game, d, seat, &hand, &hand, m, m, "discard")?;
        chosen_all.extend(chosen);
    }
    for c in chosen_all {
        if game.obj(c).zone == Zone::Hand {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
