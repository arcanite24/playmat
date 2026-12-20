//! The Fugitive Doctor: "When The Fugitive Doctor enters, investigate. Whenever The Fugitive Doctor attacks, you may
//! sacrifice a Clue. When you do, target instant or sorcery card in your graveyard gains flashback {2}{R}{G} until end
//! of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "TheFugitiveDoctor.TheFugitiveDoctorEffect",
    AsThough::PlayThen(play, mark_flashback),
)];

/// Allows casting the targeted instant or sorcery card from your graveyard for `{2}{R}{G}` until end of turn.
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
    Some(PlayWay { mana: ManaCost::parse("{2}{R}{G}").ok(), costs: Vec::new() })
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
