//! Knight of New Alara: "Each other multicolored creature you control gets +1/+1 for each of its colors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "KnightOfNewAlara.KnightOfNewAlaraEffect",
    is_other_multicolored_creature,
    Layer::ModifyPt(color_boost),
)];

/// Matches other multicolored creatures controlled by Knight of New Alara's controller.
fn is_other_multicolored_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    if id == cx.source || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let o = game.obj(id);
    o.zone == Zone::Battlefield
        && !o.phased_out
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
        && game.colors(id).len() >= 2
}

/// Adds +1/+1 for each of the creature's colors in Layer 7c.
fn color_boost(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let n = game.colors(id).len() as i32;
    (n, n)
}
