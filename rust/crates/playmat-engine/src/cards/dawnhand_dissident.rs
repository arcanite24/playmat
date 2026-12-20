//! Dawnhand Dissident: "During your turn, you may cast creature spells from among cards you own exiled with this
//! creature by removing three counters from among creatures you control in addition to paying their other costs."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] =
    &[Handler::as_though("DawnhandDissident.DawnhandDissidentEffect", AsThough::Play(play))];

/// Permits casting creature cards owned by the controller exiled with this permanent during the controller's turn,
/// adding the cost to remove three counters from among creatures they control.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile || o.owner != seat || !face.is(CardType::Creature) {
        return None;
    }
    let src_zcc = game.obj(cx.source).zcc;
    if !game
        .exiled_for_source
        .iter()
        .any(|(s, z, c)| *s == cx.source && *z == src_zcc && *c == id)
    {
        return None;
    }
    let filter = Filter::of(vec![
        Pred::Type { t: CardType::Creature },
        Pred::Controller { who: "you".into() },
    ]);
    Some(PlayWay {
        mana: None,
        costs: vec![CostDef::RemoveCountersFromAmongCost {
            filter,
            counter: String::new(),
            amount: 3,
            max: 3,
            any_controller: false,
        }],
    })
}
