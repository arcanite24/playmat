//! Children of Korlis: "Sacrifice Children of Korlis: You gain life equal to the life you've lost this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("ChildrenOfKorlis.SourceControllerLostLifeCount", life_lost)];

fn life_lost(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.player(you).life_lost
}
