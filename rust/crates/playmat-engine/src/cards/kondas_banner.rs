//! Konda's Banner: "Creatures that share a color with equipped creature get +1/+1. Creatures that share a creature
//! type with equipped creature get +1/+1."

use super::*;
use super::invasion_of_new_capenna::share_creature_types;

pub const HANDLERS: &[Handler] = &[
    Handler::continuous("KondasBanner.KondasBannerColorBoostEffect", shares_color, Layer::ModifyPt(plus_one)),
    Handler::continuous("KondasBanner.KondasBannerTypeBoostEffect", shares_type, Layer::ModifyPt(plus_one)),
];

fn equipped(game: &Game, cx: &StaticCx) -> Option<ObjId> {
    let (att, zcc) = game.obj(cx.source).attached_to?;
    if game.obj(att).zone == Zone::Battlefield && game.obj(att).zcc == zcc {
        Some(att)
    } else {
        None
    }
}

fn shares_color(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(eq) = equipped(game, cx) else { return false };
    if game.obj(id).zone != Zone::Battlefield || !game.has_type(id, CardType::Creature) {
        return false;
    }
    let eq_colors = game.colors(eq);
    !eq_colors.is_empty() && game.colors(id).iter().any(|c| eq_colors.contains(c))
}

fn shares_type(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let Some(eq) = equipped(game, cx) else { return false };
    game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
        && share_creature_types(game, eq, id)
}

fn plus_one(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (1, 1)
}
