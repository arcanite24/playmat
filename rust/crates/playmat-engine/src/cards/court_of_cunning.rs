//! Court of Cunning: "At the beginning of your upkeep, any number of target players each mill two cards. If you're
//! the monarch, each of those players mills ten cards instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CourtOfCunning.CourtOfCunningEffect", apply)];

/// Each targeted player mills two cards, or ten cards if you are the monarch.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let n = if game.monarch == Some(cx.controller()) { 10 } else { 2 };
    for t in cx.legal.iter().flatten() {
        if let Target::Player(p) = *t {
            let top: Vec<ObjId> = game.player(p).library.iter().take(n).copied().collect();
            note(game, EventKind::Milled, Some(p), None, None, top.len() as i32);
            for c in top {
                game.move_to(c, Zone::Graveyard);
            }
        }
    }
    Some(())
}
