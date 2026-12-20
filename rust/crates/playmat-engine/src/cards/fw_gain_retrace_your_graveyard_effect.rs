//! `GainRetraceYourGraveyardEffect`: cards matching `filter` in your graveyard have retrace
//! (Deeproot Historian, Six, Wrenn and Six emblem).

use super::*;
use crate::card::{CostDef, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "GainRetraceYourGraveyardEffect",
    AsThough::Play(play),
)
.args(&["duration", "filter"])];

/// Lets the controller cast matching nonland cards from their own graveyard by discarding a land card
/// as an additional cost.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let o = game.obj(id);
    if seat != cx.controller || o.zone != Zone::Graveyard || o.owner != cx.controller {
        return None;
    }
    if face.is(CardType::Land) || !cx.matches(game, 0, id) {
        return None;
    }
    Some(PlayWay {
        mana: None,
        costs: vec![CostDef::DiscardCardCost {
            filter: Filter(vec![Pred::Type { t: CardType::Land }]),
            amount: 1,
            different_names: false,
            random: false,
        }],
    })
}
