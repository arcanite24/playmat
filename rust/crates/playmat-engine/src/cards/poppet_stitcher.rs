//! Poppet Stitcher // Poppet Factory: "Creature tokens you control lose all abilities and have base power and
//! toughness 3/3."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "PoppetStitcher.PoppetFactoryEffect",
    controlled_creature_token,
    Layer::LoseAllAbilities,
)
.and_layers(&[Layer::SetPt(set_3_3)])];

/// Matches creature tokens you control while Poppet Factory remains on the battlefield.
fn controlled_creature_token(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let o = game.obj(id);
    game.obj(cx.source).zone == Zone::Battlefield
        && o.zone == Zone::Battlefield
        && o.controller == cx.controller
        && o.token
        && game.has_type(id, CardType::Creature)
}

/// Sets base power and toughness to 3/3 in Layer 7b.
fn set_3_3(_: &Game, _: &StaticCx, _: ObjId) -> (i32, i32) {
    (3, 3)
}
