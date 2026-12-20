//! `CommanderGreatestManaValue`: the greatest mana value among your commanders across all zones.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CommanderGreatestManaValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you)
        .commanders
        .iter()
        .map(|&c| game.obj(c).def.mana_value() as i32)
        .max()
        .unwrap_or(0)
}
