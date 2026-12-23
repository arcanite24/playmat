//! Verge Rangers: "As long as an opponent controls more lands than you, you may play lands from
//! the top of your library."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("VergeRangers.VergeRangersEffect", AsThough::Play(play))];

fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if game.obj(cx.source).zone != Zone::Battlefield
        || seat != cx.controller
        || game.obj(id).zone != Zone::Library
        || game.obj(id).owner != seat
        || !face.is(CardType::Land)
        || game.player(seat).library.first().copied() != Some(id)
    {
        return None;
    }
    let my_lands = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == seat && game.has_type(p, CardType::Land))
        .count();
    let opp_more = game.opponents_of(seat).into_iter().any(|opp| {
        game.battlefield
            .iter()
            .filter(|&&p| game.obj(p).controller == opp && game.has_type(p, CardType::Land))
            .count()
            > my_lands
    });
    opp_more.then(PlayWay::default)
}
