//! Into the Pit: "You may look at the top card of your library any time. You may cast spells from the top of your
//! library by sacrificing a nonland permanent in addition to paying their other costs."

use super::*;
use crate::card::{CostDef, Pred};

pub const HANDLERS: &[Handler] = &[Handler::as_though("IntoThePit.IntoThePitEffect", AsThough::Play(play))];

fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let top = game.player(seat).library.first().copied();
    if seat != cx.controller
        || game.obj(id).zone != Zone::Library
        || game.obj(id).owner != seat
        || top != Some(id)
        || face.is(CardType::Land)
    {
        return None;
    }
    let nonland = Filter::of(vec![Pred::Not { x: Box::new(Pred::Type { t: CardType::Land }) }]);
    Some(PlayWay {
        mana: Some(face.cost.clone()),
        costs: vec![CostDef::SacrificeTargetCost { filter: nonland, amount: 1 }],
    })
}
