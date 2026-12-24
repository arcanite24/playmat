//! Return the Past: "During your turn, each instant and sorcery card in your graveyard has flashback. Its flashback
//! cost is equal to its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "ReturnThePast.ReturnThePastEffect",
    AsThough::PlayThen(play_flashback, mark_flashback),
)];

/// Allows casting instant and sorcery cards from your graveyard during your turn for their mana cost.
fn play_flashback(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != seat {
        return None;
    }
    if !face.is(CardType::Instant) && !face.is(CardType::Sorcery) {
        return None;
    }
    if face.cost.is_empty() && !o.def.cost.is_empty() {
        return None;
    }
    Some(PlayWay { mana: Some(face.cost.clone()), costs: Vec::new() })
}

/// Exiles the spell when it leaves the stack, matching flashback's exile replacement.
fn mark_flashback(
    game: &mut Game,
    _d: &mut dyn Decider,
    _source: ObjId,
    _controller: Seat,
    spell: ObjId,
) -> Option<()> {
    game.obj_mut(spell).flashback = true;
    Some(())
}
