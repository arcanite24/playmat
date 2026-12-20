//! `GreatestCommanderManaValue`: the greatest mana value among commanders owned by the
//! controller on the battlefield or in the command zone.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("GreatestCommanderManaValue", greatest_commander_mana_value)];

fn greatest_commander_mana_value(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you)
        .commanders
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            matches!(o.zone, Zone::Battlefield | Zone::Command)
                && !(o.zone == Zone::Battlefield && o.phased_out)
        })
        .map(|id| game.obj(id).def.mana_value() as i32)
        .max()
        .unwrap_or(0)
}
