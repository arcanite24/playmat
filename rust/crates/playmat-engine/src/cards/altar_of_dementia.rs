//! Altar of Dementia: "Sacrifice a creature: Target player mills cards equal to the sacrificed creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AltarOfDementia.AltarOfDementiaEffect", apply)];

/// The target player mills cards equal to the sacrificed creature's power (when positive).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let amount = cx.item.sacrificed_stats[0];
    if amount > 0 {
        let top: Vec<ObjId> = game.player(p).library.iter().take(amount as usize).copied().collect();
        note(game, EventKind::Milled, Some(p), None, None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
