//! Wheel of Misfortune: "Each player secretly chooses a number 0 or greater, then all players reveal those numbers
//! simultaneously and determine the highest and lowest numbers revealed this way. Wheel of Misfortune deals damage
//! equal to the highest number to each player who chose that number. Each player who didn't choose the lowest number
//! discards their hand, then draws seven cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WheelOfMisfortune.WheelOfMisfortuneEffect", apply)];

/// Collects a non-negative number from each player, reveals them, deals the highest number as damage to players who
/// chose it, and makes players who did not choose the lowest number discard their hands and draw seven cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let seats = game.seats();
    let mut choices: Vec<(Seat, i32)> = Vec::new();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        if game.player(p).lost {
            continue;
        }
        let q = Query::Amount { min: 0, max: 1000 };
        let val = loop {
            match ask(game, d, p, &q) {
                Answer::Int(n) if (0..=1000).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        choices.push((p, val));
    }
    if log::kept(game) {
        for &(p, val) in &choices {
            log::inform(game, format!("{} chose {val}", log::player(p)));
        }
    }
    let max_val = choices.iter().map(|&(_, v)| v).max().unwrap_or(0);
    let min_val = choices.iter().map(|&(_, v)| v).min().unwrap_or(0);
    if log::kept(game) {
        log::inform(game, format!("The highest number chosen was {max_val}"));
        log::inform(game, format!("The lowest number chosen was {min_val}"));
    }
    for (p, val) in choices {
        if val == max_val && max_val > 0 {
            deal_damage(game, src, Target::Player(p), max_val, false);
        }
        if val != min_val {
            let hand = game.player(p).hand.clone();
            let mut any = false;
            for c in hand {
                if game.obj(c).zone == Zone::Hand {
                    discard_card(game, p, c);
                    any = true;
                }
            }
            if any {
                game.discarded_cards();
            }
            draw(game, p, 7);
        }
    }
    Some(())
}
