//! Gwenom, Remorseless: "Whenever Gwenom attacks, until end of turn you may look at the top card of your library any
//! time and you may play cards from the top of your library. If you cast a spell this way, pay life equal to its mana
//! value rather than pay its mana cost."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "GwenomRemorseless.GwenomRemorselessPlayTopCardEffect",
    AsThough::Play(play_top),
)];

fn play_top(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Library {
        return None;
    }
    if game.player(seat).library.first().copied() != Some(id) {
        return None;
    }
    if face.types.contains(&CardType::Land) {
        return Some(PlayWay::default());
    }
    let mv = face.mana_value() as i32;
    Some(PlayWay {
        mana: Some(ManaCost::default()),
        costs: vec![CostDef::PayLifeCost { amount: mv }],
    })
}
