//! Advice from the Fae: "Look at the top five cards of your library. If you control more creatures than each other
//! player, put two of those cards into your hand. Otherwise, put one of them into your hand. Then put the rest on
//! the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("AdviceFromTheFae.AdviceFromTheFaeCondition", check)];

fn creature_count(game: &Game, seat: Seat) -> usize {
    game.battlefield
        .iter()
        .filter(|&&p| !game.obj(p).phased_out && game.obj(p).controller == seat && game.has_type(p, CardType::Creature))
        .count()
}

fn check(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mine = creature_count(game, you);
    let max_other = (0..game.seats())
        .filter(|&s| s != you && !game.player(s).lost)
        .map(|s| creature_count(game, s))
        .max()
        .unwrap_or(0);
    mine > max_other
}
