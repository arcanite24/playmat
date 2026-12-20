//! Underworld Breach: "Each nonland card in your graveyard has escape. The escape cost is equal to the card's mana
//! cost plus exile three other cards from your graveyard. At the beginning of the end step, sacrifice Underworld
//! Breach."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "UnderworldBreach.UnderworldBreachEffect",
    AsThough::Play(play),
)];

/// Lets the controller cast nonland cards with a payable mana cost from their graveyard by exiling three other cards
/// from their graveyard as an additional cost.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != seat {
        return None;
    }
    if face.types.contains(&CardType::Land) || face.cost.unpayable || face.cost.text.is_empty() {
        return None;
    }
    let other_cards = game.player(seat).graveyard.iter().filter(|&&c| c != id).count();
    if other_cards < 3 {
        return None;
    }
    Some(PlayWay {
        mana: None,
        costs: vec![CostDef::ExileFromGraveCost { amount: 3, filter: Filter(vec![Pred::Another]) }],
    })
}
