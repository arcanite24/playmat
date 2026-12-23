//! `PermanentEnteringBattlefieldManaValue`: the mana value of the permanent that triggered the resolving
//! enters-the-battlefield ability (`StackItem::entering`).

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("PermanentEnteringBattlefieldManaValue", entering_mana_value)];

fn entering_mana_value(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.resolving_item
        .as_ref()
        .and_then(|i| i.entering)
        .map_or(0, |id| game.obj(id).def.mana_value() as i32)
}
