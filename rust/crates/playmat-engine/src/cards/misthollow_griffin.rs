//! Misthollow Griffin: "Flying. You may cast Misthollow Griffin from exile."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("MisthollowGriffin.MisthollowGriffinPlayEffect", AsThough::Play(play)).in_any_zone()];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: this card may be cast from exile by its owner for its own mana cost.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    (id == cx.source && seat == cx.controller && o.owner == seat && o.zone == Zone::Exile).then(PlayWay::default)
}
