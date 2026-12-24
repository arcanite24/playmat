//! Alpha Status counts other creatures that share a creature type with the enchanted creature.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("AlphaStatusDynamicValue", shared_creatures)];

fn shared_creatures(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let Some(enchanted) = game.attached(source) else {
        return 0;
    };
    let enchanted_types = game.obj(enchanted).def.subtypes.clone();
    game.battlefield
        .iter()
        .copied()
        .filter(|id| *id != enchanted && game.has_type(*id, crate::card::CardType::Creature))
        .filter(|id| enchanted_types.iter().any(|kind| game.has_subtype(*id, kind)))
        .count() as i32
        * 2
}
