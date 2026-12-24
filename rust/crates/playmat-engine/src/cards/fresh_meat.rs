//! Fresh Meat: create a 3/3 Beast for each creature put into your graveyard from the battlefield this turn.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("FreshMeatDynamicValue", creatures_died_by_controller)];

fn creatures_died_by_controller(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.died.iter().filter(|&&controller| controller == you).count() as i32
}
