//! Curse of Thirst: "At the beginning of enchanted player's upkeep, Curse of Thirst deals damage to that player
//! equal to the number of Curses attached to them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("CursesAttachedCount", attached_curses)];

fn attached_curses(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let Some(player) = game.obj(source).attached_to_player else { return 0 };
    game.battlefield
        .iter()
        .filter(|id| game.obj(**id).attached_to_player == Some(player) && game.has_subtype(**id, "Curse"))
        .count() as i32
}
