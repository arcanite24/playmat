//! Hedron Matrix: "Equipped creature gets +X/+X, where X is its mana value. Equip {4}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "HedronMatrix.HedronMatrixEffect",
    is_equipped,
    Layer::ModifyPt(mana_value_boost),
)];

/// Matches the creature equipped by Hedron Matrix while both remain on the battlefield.
fn is_equipped(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
        && game.obj(id).zone == Zone::Battlefield
}

/// Boosts power and toughness each by the equipped creature's mana value.
fn mana_value_boost(game: &Game, _: &StaticCx, id: ObjId) -> (i32, i32) {
    let mv = game.obj(id).def.mana_value() as i32;
    (mv, mv)
}
