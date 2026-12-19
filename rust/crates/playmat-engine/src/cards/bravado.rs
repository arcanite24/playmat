//! Bravado: "Enchant creature. Enchanted creature gets +1/+1 for each other creature you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "Bravado.BravadoBoostEnchantedEffect",
    is_enchanted,
    Layer::ModifyPt(other_controlled_creatures),
)];

/// Matches the creature Bravado is attached to while both are on the battlefield.
fn is_enchanted(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.attached(cx.source) == Some(id)
}

/// Grants +1/+1 for each other creature on the battlefield controlled by Bravado's controller.
fn other_controlled_creatures(game: &Game, cx: &StaticCx, id: ObjId) -> (i32, i32) {
    let count = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| o != id && game.obj(o).controller == cx.controller && game.has_type(o, CardType::Creature))
        .count() as i32;
    (count, count)
}
