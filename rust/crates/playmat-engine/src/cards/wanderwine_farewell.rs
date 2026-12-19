//! Wanderwine Farewell: "Convoke. Return one or two target nonland permanents to their owners' hands. Then if you
//! control a Merfolk, create a 1/1 white and blue Merfolk creature token for each permanent returned to its owner's
//! hand this way."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WanderwineFarewell.WanderwineFarewellEffect", apply).tokens(&["MerfolkWhiteBlueToken"])];

/// Returns each still-on-battlefield target nonland permanent to its owner's hand, then if you control a Merfolk,
/// creates a 1/1 white and blue Merfolk creature token for each permanent returned (`count` is taken before the move,
/// matching Java's `WanderwineFarewellEffect.apply`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let targets: Vec<ObjId> = cx.objs(0).into_iter().filter(|&o| game.obj(o).zone == Zone::Battlefield).collect();
    let count = targets.len() as i32;
    if count < 1 {
        return Some(());
    }
    for o in targets {
        game.move_to(o, Zone::Hand);
    }
    let controls_merfolk =
        game.battlefield.iter().any(|&o| game.obj(o).controller == you && game.has_subtype(o, "Merfolk"));
    if controls_merfolk {
        if let Some(tok) = cx.tokens.first() {
            cx.create_tokens(game, d, tok, count);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
