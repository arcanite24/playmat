//! Cephalid Vandal: "At the beginning of your upkeep, put a shred counter on Cephalid Vandal. Then mill a card for
//! each shred counter on Cephalid Vandal."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CephalidVandal.CephalidVandalEffect", apply)];

/// Mills a card for each shred counter on Cephalid Vandal.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let count = game.obj(cx.source_id()).counter("shred");
    if count > 0 {
        let controller = cx.controller();
        let top: Vec<ObjId> = game.player(controller).library.iter().take(count as usize).copied().collect();
        note(game, EventKind::Milled, Some(controller), Some(cx.source_id()), None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
