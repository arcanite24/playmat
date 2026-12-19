//! Confession Dial: "{T}: Target legendary creature card in your graveyard gains escape until end of turn. The escape
//! cost is equal to its mana cost plus exile three other cards from your graveyard."

use super::*;
use crate::card::CardDef;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "ConfessionDial.ConfessionDialEffect",
    AsThough::PlayThen(play, mark_escaped),
)];

/// Allows casting the targeted card from your graveyard for its mana cost plus exiling three other cards from your
/// graveyard until end of turn.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || cx.target_obj(game, 0) != Some(id) {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != seat || face.cost.text.is_empty() {
        return None;
    }
    Some(PlayWay {
        mana: Some(face.cost.clone()),
        costs: vec![CostDef::ExileFromGraveCost { amount: 3, filter: Filter(vec![Pred::Another]) }],
    })
}

/// Marks the spell as escaped so `EscapesWithAbility` and similar checks see it.
fn mark_escaped(game: &mut Game, _: &mut dyn Decider, _: ObjId, _: Seat, spell: ObjId) -> Option<()> {
    game.obj_mut(spell).escaped = true;
    Some(())
}
