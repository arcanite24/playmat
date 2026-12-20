//! Flamewar, Brash Veteran: "{1}, Discard your hand: Put all exiled cards you own with intel counters on them into
//! your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FlamewarBrashVeteran.FlamewarBrashVeteranEffect", apply)];

/// Moves all exiled cards owned by the controller with intel counters on them into the controller's hand.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).owner == controller && game.obj(c).counter("intel") > 0)
        .collect();
    for c in cards {
        game.move_to(c, Zone::Hand);
    }
    Some(())
}
