//! Silas Renn, Seeker Adept: "Deathtouch. Whenever Silas Renn, Seeker Adept deals combat damage to a player, choose
//! target artifact card in your graveyard. You may cast that card this turn. Partner"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("SilasRennSeekerAdept.SilasRennSeekerAdeptPlayEffect", AsThough::Play(play))];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: you may cast the targeted artifact card from your graveyard this turn.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    (cx.target_obj(game, 0) == Some(id)
        && seat == cx.controller
        && !face.is(CardType::Land)
        && game.obj(id).zone == Zone::Graveyard)
    .then(PlayWay::default)
}
