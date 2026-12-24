//! Heidegger, Shinra Executive: "At the beginning of your end step, create a number of 1/1 white Soldier creature
//! tokens equal to the number of opponents who control more creatures than you."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("HeideggerShinraExecutive.HeideggerShinraExecutiveValue", opponents_with_more)];

fn opponents_with_more(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let count_for = |seat: Seat| -> usize {
        game.battlefield
            .iter()
            .filter(|&&id| game.obj(id).controller == seat && game.has_type(id, CardType::Creature))
            .count()
    };
    let yours = count_for(you);
    (0..game.seats())
        .filter(|&opp| opp != you && count_for(opp) > yours)
        .count() as i32
}
