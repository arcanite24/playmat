//! Refurbished Familiar: "When Refurbished Familiar enters the battlefield, each opponent discards a card. For each
//! opponent who can't, you draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RefurbishedFamiliar.RefurbishedFamiliarEffect", apply)];

/// Each opponent discards a card; you draw a card for each opponent who discarded nothing.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut to_draw = 0usize;
    for i in 1..seats {
        let opp = (you + i) % seats;
        if game.player(opp).lost {
            continue;
        }
        let discarded = discard(game, d, opp, 1);
        if d.stopped() {
            return None;
        }
        if discarded.is_empty() {
            to_draw += 1;
        }
    }
    if to_draw > 0 {
        draw(game, you, to_draw);
    }
    Some(())
}
