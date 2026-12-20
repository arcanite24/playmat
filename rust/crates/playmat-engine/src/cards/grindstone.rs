//! Grindstone: "{3}, {T}: Target player mills two cards. If two cards that share a color were milled this way, repeat
//! this process."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Grindstone.GrindstoneEffect", apply)];

/// Mills two cards from the target player's library repeatedly while two milled cards share a color.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.player(0) else { return Some(()) };
    let possible_iterations = game.player(target).library.len() / 2;
    let mut iteration = 0usize;
    loop {
        iteration += 1;
        if iteration > possible_iterations + 20 {
            game.player_mut(cx.controller()).drew = true;
            return Some(());
        }
        let top: Vec<ObjId> = game.player(target).library.iter().take(2).copied().collect();
        note(game, EventKind::Milled, Some(target), None, None, top.len() as i32);
        let mut milled = Vec::new();
        for c in top {
            game.move_to(c, Zone::Graveyard);
            if game.obj(c).zone == Zone::Graveyard {
                milled.push(c);
            }
        }
        if milled.len() < 2 {
            break;
        }
        let mut shared = false;
        'outer: for i in 0..milled.len() {
            let colors1 = game.colors(milled[i]);
            if colors1.is_empty() {
                continue;
            }
            for &other in &milled[(i + 1)..] {
                let colors2 = game.colors(other);
                if colors1.iter().any(|c| colors2.contains(c)) {
                    shared = true;
                    break 'outer;
                }
            }
        }
        if !shared {
            break;
        }
    }
    Some(())
}
