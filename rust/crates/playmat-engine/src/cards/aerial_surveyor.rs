//! Aerial Surveyor: "Flying. Whenever Aerial Surveyor attacks, if defending player controls more lands than you,
//! search your library for a basic Plains card, put it onto the battlefield tapped, then shuffle. Crew 2."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("AerialSurveyor.AerialSurveyorCondition", defending_has_more_lands)];

fn defending_has_more_lands(game: &Game, you: Seat, source: ObjId) -> bool {
    let Some(defender) = game.obj(source).attacking else {
        return false;
    };
    let your_lands = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == you && game.has_type(id, CardType::Land))
        .count();
    let their_lands = game
        .battlefield
        .iter()
        .filter(|&&id| game.obj(id).controller == defender && game.has_type(id, CardType::Land))
        .count();
    their_lands > your_lands
}
