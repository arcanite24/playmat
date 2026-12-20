//! Desdemona, Freedom's Edge: "Vigilance. Whenever Desdemona, Freedom's Edge attacks, target creature card in your
//! graveyard that's an artifact or that has mana value 3 or less gains escape until end of turn. The escape cost is
//! equal to its mana cost plus exile two other cards from your graveyard."

use super::*;
use crate::card::{Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "DesdemonaFreedomsEdge.DesdemonaFreedomsEdgeEffect",
    AsThough::PlayThen(can_escape, mark_escaped),
)];

/// Allows casting the targeted card from your graveyard for its mana cost plus exiling two other cards from it.
fn can_escape(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Graveyard || cx.target_obj(game, 0) != Some(id) {
        return None;
    }
    if face.cost.unpayable || face.cost.text.is_empty() {
        return None;
    }
    let exile = CostDef::ExileFromGraveCost { amount: 2, filter: Filter(vec![Pred::Another]) };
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
