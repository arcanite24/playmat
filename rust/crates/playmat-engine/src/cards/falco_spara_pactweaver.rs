//! Falco Spara, Pactweaver: "You may look at the top card of your library any time. You may cast spells from the top
//! of your library by removing a counter from a creature you control in addition to paying their other costs."

use super::*;
use crate::card::{CostDef, Filter, Pred};

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("FalcoSparaPactweaver.FalcoSparaPactweaverEffect", AsThough::Play(play))];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: allows casting a nonland spell from the top of your library by removing a counter
/// from a creature you control in addition to paying its other costs. Checks directly that a controlled creature has
/// at least one counter, because `CostDef::RemoveCountersFromAmongCost::can_pay` follows XMage's
/// `canChooseOrAlreadyChosen` and matches permanents even without counters.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if o.owner != seat || o.zone != Zone::Library || game.player(seat).library.first() != Some(&id) {
        return None;
    }
    if face.is(CardType::Land) {
        return None;
    }
    let has_counter = game.battlefield.iter().copied().any(|p| {
        game.obj(p).controller == seat
            && game.has_type(p, CardType::Creature)
            && game.obj(p).counters.iter().any(|(_, n)| *n > 0)
    });
    if !has_counter {
        return None;
    }
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Controller { who: "you".into() }]);
    Some(PlayWay {
        mana: None,
        costs: vec![CostDef::RemoveCountersFromAmongCost {
            filter,
            counter: String::new(),
            amount: 1,
            max: 1,
            any_controller: false,
        }],
    })
}
