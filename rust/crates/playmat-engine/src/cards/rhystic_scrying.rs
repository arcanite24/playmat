//! Rhystic Scrying: "Draw three cards. Then if any player pays {2}, discard three cards."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::effect("RhysticScrying.RhysticScryingEffect", apply)];

/// In turn order starting with the controller, offers each player who can pay {2} the option to pay it; if any player
/// pays, the controller discards three cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let cost = ManaCost { generic: 2, ..ManaCost::default() };
    let n = game.seats();
    let players: Vec<Seat> = (0..n).map(|i| (you + i) % n).filter(|&p| !game.player(p).lost).collect();
    let mut paid = false;
    for p in players {
        if !can_pay(game, p, &cost) {
            continue;
        }
        let message = format!("Pay {{2}} for {}?", log::object(game, src));
        if !choose_use(game, d, p, &message)? {
            continue;
        }
        if pay_mana(game, d, p, &cost) {
            if log::kept(game) {
                log::inform(game, format!("{} pays the cost for {}", log::player(p), log::object(game, src)));
            }
            paid = true;
            break;
        }
        if d.stopped() {
            return None;
        }
    }
    if paid {
        discard(game, d, you, 3);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
