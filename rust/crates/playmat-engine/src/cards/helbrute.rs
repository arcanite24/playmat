//! Helbrute: "Haste. Sarcophagus: You may cast Helbrute from your graveyard by exiling another creature card from your
//! graveyard in addition to paying its other costs."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::as_though("Helbrute.HelbruteEffect", AsThough::Play(play)).in_any_zone()];

/// Allows casting Helbrute from your graveyard by exiling another creature card from your graveyard in addition to
/// paying its mana cost.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if id != cx.source || seat != cx.controller || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    if face.cost.unpayable || face.cost.text.is_empty() {
        return None;
    }
    let exile = CostDef::ExileFromGraveCost {
        amount: 1,
        filter: Filter(vec![Pred::Another, Pred::Type { t: CardType::Creature }]),
    };
    if !can_pay_cost(game, seat, id, &exile) {
        return None;
    }
    Some(PlayWay { mana: Some(face.cost.clone()), costs: vec![exile] })
}
