//! `BirthOfTheImperiumValue`: twice the number of opponents who control fewer creatures than you,
//! or 0 if you control no creatures.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value("BirthOfTheImperiumValue", calc)];

fn calc(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    let yours = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Creature))
        .count();
    if yours == 0 {
        return 0;
    }
    let fewer = (0..game.seats())
        .filter(|&p| p != you)
        .filter(|&opp| {
            let theirs = game
                .battlefield
                .iter()
                .filter(|&&id| {
                    game.obj(id).controller == opp && game.has_type(id, CardType::Creature)
                })
                .count();
            theirs < yours
        })
        .count();
    (fewer as i32) * 2
}
