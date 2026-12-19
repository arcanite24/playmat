//! Broken Ambitions: "Counter target spell unless its controller pays {X}. Clash with an opponent. If you win,
//! that spell's controller mills four cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BrokenAmbitions.BrokenAmbitionsEffect", apply)];

/// Clashes with an opponent; if the controller wins, the targeted spell's controller mills four cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    let p = game.obj(spell).controller;
    if game.player(p).lost {
        return Some(());
    }
    let (won, _) = do_clash(game, d, cx.controller(), cx.source)?;
    if won {
        let top: Vec<ObjId> = game.player(p).library.iter().take(4).copied().collect();
        note(game, EventKind::Milled, Some(p), None, None, top.len() as i32);
        for c in top {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
