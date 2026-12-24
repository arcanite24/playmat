//! Priest of the Blessed Graf: "At the beginning of your end step, create X 1/1 white Spirit creature tokens with
//! flying, where X is the number of opponents who control more lands than you."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "PriestOfTheBlessedGraf.PriestOfTheBlessedGrafValue",
    opponents_with_more_lands,
)];

fn land_count(game: &Game, seat: Seat) -> usize {
    game.battlefield
        .iter()
        .filter(|&&p| !game.obj(p).phased_out && game.obj(p).controller == seat && game.has_type(p, CardType::Land))
        .count()
}

fn opponents_with_more_lands(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let mine = land_count(game, you);
    (0..game.seats())
        .filter(|&p| p != you && !game.player(p).lost && land_count(game, p) > mine)
        .count() as i32
}
