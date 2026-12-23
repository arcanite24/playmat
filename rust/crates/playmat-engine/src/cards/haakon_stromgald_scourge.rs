//! Haakon, Stromgald Scourge:
//! - "You may cast Haakon, Stromgald Scourge from your graveyard, but not from anywhere else."
//! - "As long as Haakon is on the battlefield, you may cast Knight spells from your graveyard."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("HaakonStromgaldScourge.HaakonStromgaldScourgePlayEffect", AsThough::Play(play_from_gy))
        .in_any_zone(),
    Handler::rule("HaakonStromgaldScourge.HaakonStromgaldScourgePlayEffect2", Rule::CantCast(cant_cast_elsewhere))
        .in_any_zone(),
];

fn play_from_gy(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if id == cx.source && seat == cx.controller && game.obj(id).zone == Zone::Graveyard {
        Some(PlayWay::default())
    } else {
        None
    }
}

fn cant_cast_elsewhere(game: &Game, cx: &StaticCx, _seat: Seat, id: ObjId, _face: &CardDef) -> bool {
    id == cx.source && game.obj(id).zone != Zone::Graveyard
}
