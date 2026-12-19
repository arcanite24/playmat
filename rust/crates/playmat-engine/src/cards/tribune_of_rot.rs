//! Tribune of Rot: "Whenever Tribune of Rot attacks, mill two cards. For each creature card milled this way, create
//! a 1/1 green Saproling creature token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TribuneOfRot.TribuneOfRotEffect", apply).tokens(&["SaprolingToken"])];

/// Mills two cards and creates a 1/1 green Saproling token for each creature card that went to the graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(you).library.iter().take(2).copied().collect();
    if !top.is_empty() {
        note(game, EventKind::Milled, Some(you), None, None, top.len() as i32);
    }
    for &c in &top {
        game.move_to(c, Zone::Graveyard);
    }
    let creatures = top
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Graveyard && game.has_type(c, CardType::Creature))
        .count() as i32;
    if creatures > 0 {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, creatures);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
