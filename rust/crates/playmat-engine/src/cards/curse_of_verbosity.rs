//! Curse of Verbosity: "Whenever enchanted player is attacked, you draw a card. Each opponent attacking that player
//! does the same."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CurseOfVerbosity.CurseOfVerbosityEffect", apply)];

/// Draws a card for the controller and for each opponent currently attacking the enchanted player.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = game.obj(cx.source_id());
    let enchanted = if src.zone == Zone::Battlefield && src.zcc == cx.source.1 {
        src.attached_to_player
    } else {
        src.lki_attached_to_player
    };
    let Some(enchanted) = enchanted else { return Some(()) };
    let mut drawers = Vec::new();
    for p in game.battlefield.iter().copied() {
        let o = game.obj(p);
        if o.attacking == Some(enchanted) && o.attacking_pw.is_none() && o.controller != you && !drawers.contains(&o.controller) {
            drawers.push(o.controller);
        }
    }
    if !drawers.contains(&you) {
        drawers.push(you);
    }
    for seat in 0..game.seats() {
        if drawers.contains(&seat) {
            draw(game, seat, 1);
        }
    }
    Some(())
}
