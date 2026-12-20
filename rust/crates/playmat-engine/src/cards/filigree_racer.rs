//! Filigree Racer: "When Filigree Racer enters, you get {E}{E}{E}{E}. Whenever Filigree Racer attacks, you may pay
//! {E}{E}. When you do, target instant or sorcery card in your graveyard gains jump-start until end of turn. Crew 1"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "FiligreeRacer.FiligreeRacerEffect",
    AsThough::PlayThen(play, mark_flashback),
)];

/// Allows casting the targeted instant or sorcery card from your graveyard for its mana cost plus discarding a card
/// (`JumpStartAbility`) until end of turn.
fn play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    let target = cx.target_obj(game, 0)?;
    if id != target || seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != seat {
        return None;
    }
    if !face.is(CardType::Instant) && !face.is(CardType::Sorcery) {
        return None;
    }
    if game.player(seat).hand.is_empty() {
        return None;
    }
    Some(PlayWay {
        mana: Some(face.cost.clone()),
        costs: vec![CostDef::DiscardCardCost {
            filter: crate::card::Filter(Vec::new()),
            amount: 1,
            different_names: false,
            random: false,
        }],
    })
}

/// Exiles the spell when it leaves the stack, matching jump-start's exile replacement (`flashback = true`).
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
