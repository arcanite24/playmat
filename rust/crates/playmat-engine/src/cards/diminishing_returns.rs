//! Diminishing Returns: "Each player shuffles their hand and graveyard into their library. You exile the top ten
//! cards of your library. Then each player draws up to seven cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DiminishingReturns.DiminishingReturnsEffect", apply)];

/// Exiles the top ten cards of the controller's library, then asks each living player in turn order how many cards
/// (0 to 7) to draw and draws that many.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(10).copied().collect();
    for c in top {
        game.move_to(c, Zone::Exile);
    }
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let amount = loop {
            match ask(game, d, p, &Query::Amount { min: 0, max: 7 }) {
                Answer::Int(n) if (0..=7).contains(&n) => break n,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if amount > 0 {
            draw(game, p, amount as usize);
        }
    }
    Some(())
}
