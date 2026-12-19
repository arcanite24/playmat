//! Plague of Vermin: "Starting with you, each player may pay any amount of life. Repeat this process until no one
//! pays life. Each player creates a 1/1 black Rat creature token for each 1 life they paid this way."

use super::*;
use std::collections::HashMap;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PlagueOfVermin.PlagueOfVerminEffect", apply).tokens(&["RatToken"])];

/// Repeats life-payment rounds in turn order starting with the controller until no player pays, then creates that
/// many 1/1 black Rat tokens for each player who paid life.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut paid_by: HashMap<Seat, i32> = HashMap::new();
    let mut cur = you;
    let mut first_inactive: Option<Seat> = None;

    while !game.player(you).lost {
        if first_inactive.is_none() {
            first_inactive = Some(cur);
        }
        if !game.player(cur).lost
            && choose_use(game, d, cur, "Pay life to create that many 1/1 Rat tokens?")?
        {
            // Match XMage's bound (`controller.getLife()`) in PlagueOfVerminEffect.
            let max = game.player(you).life;
            let amount = if max <= 0 {
                0
            } else {
                loop {
                    match ask(game, d, cur, &Query::Amount { min: 0, max }) {
                        Answer::Int(n) if (0..=max).contains(&n) => break n,
                        Answer::Stop => return None,
                        _ => {}
                    }
                    if d.stopped() {
                        return None;
                    }
                }
            };
            if amount > 0 {
                lose_life(game, cur, amount);
                *paid_by.entry(cur).or_insert(0) += amount;
            }
            if log::kept(game) {
                let name = game.obj(cx.source_id()).name().to_string();
                let logged = paid_by.get(&cur).map_or_else(|| "null".to_string(), |v| v.to_string());
                log::inform(game, format!("{name}: {} pays {logged} life", log::player(cur)));
            }
            first_inactive = None;
        }
        cur = (cur + 1) % seats;
        if Some(cur) == first_inactive {
            break;
        }
    }

    let Some(token) = cx.tokens.first() else { return Some(()) };
    for i in 0..seats {
        let p = (you + i) % seats;
        if let Some(&n) = paid_by.get(&p) {
            if n > 0 && !game.player(p).lost {
                cx.run_as(game, d, &[token_effect(token, n)], p);
                if d.stopped() {
                    return None;
                }
            }
        }
    }
    Some(())
}
