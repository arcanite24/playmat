//! Light from Within: "Chroma: Each creature you control gets +1/+1 for each white mana symbol in its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "LightFromWithin.LightFromWithinEffect",
    controlled_creature,
    Layer::ModifyPt(chroma_boost),
)];

/// Matches creatures you control while Light from Within remains on the battlefield.
fn controlled_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && game.has_type(id, CardType::Creature)
}

/// +1/+1 for each white mana symbol in the creature's mana cost.
fn chroma_boost(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let w = game.obj(id).def.cost.colored[Color::W.index()] as i32;
    (w, w)
}
