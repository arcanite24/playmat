//! Snort: "Each player may discard their hand and draw five cards. Then Snort deals 5 damage to each opponent who
//! discarded their hand this way. Flashback {5}{R}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Snort.SnortEffect", apply)];

/// Asks each player starting with the controller whether to discard their hand and draw five cards (opponents are
/// warned they will take 5 damage), performs the discards and draws in player order, then deals 5 damage to each
/// opponent who chose to discard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut to_discard = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let msg = if p == you {
            "Discard your hand and draw five cards?"
        } else {
            "Discard your hand, draw five cards, and be dealt 5 damage?"
        };
        if choose_use(game, d, p, msg)? {
            log::inform(game, format!("{} chooses to discard and draw five", log::player(p)));
            to_discard.push(p);
        } else {
            log::inform(game, format!("{} chooses not to discard", log::player(p)));
        }
    }
    for &p in &to_discard {
        let hand = game.player(p).hand.clone();
        for c in hand {
            if game.obj(c).zone == Zone::Hand {
                discard_card(game, p, c);
            }
        }
        draw(game, p, 5);
    }
    for &p in &to_discard {
        if p != you && !game.player(p).lost {
            deal_damage(game, cx.source_id(), Target::Player(p), 5, false);
        }
    }
    Some(())
}
