//! The Master of Keys: "Flying. When The Master of Keys enters, put X +1/+1 counters on it and mill twice X cards.
//! Each enchantment card in your graveyard has escape. The escape cost is equal to the card's mana cost plus exile
//! three other cards from your graveyard."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "TheMasterOfKeys.TheMasterOfKeysEffect",
    AsThough::PlayThen(can_escape, mark_escaped),
)];

/// Allows casting any enchantment card in your graveyard for its mana cost plus exiling three other cards from your
/// graveyard while The Master of Keys is on the battlefield.
fn can_escape(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield || game.obj(id).zone != Zone::Graveyard {
        return None;
    }
    if game.abilities_lost_at(cx.source).is_some_and(|at| cx.timestamp < at) {
        return None;
    }
    if !face.is(CardType::Enchantment) || face.cost.unpayable || face.cost.text.is_empty() {
        return None;
    }
    let exile = CostDef::ExileFromGraveCost { amount: 3, filter: Filter(vec![Pred::Another]) };
    if !can_pay_cost(game, seat, id, &exile) {
        return None;
    }
    Some(PlayWay { mana: Some(face.cost.clone()), costs: vec![exile] })
}

/// Marks the spell cast via this escape grant as escaped.
fn mark_escaped(
    game: &mut Game,
    _d: &mut dyn Decider,
    _source: ObjId,
    _controller: Seat,
    spell: ObjId,
) -> Option<()> {
    game.obj_mut(spell).escaped = true;
    Some(())
}
