//! Johann, Apprentice Sorcerer: "You may look at the top card of your library any time. Once each turn, you may
//! cast an instant or sorcery spell from the top of your library."

use super::*;
use crate::card::CardType;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "JohannApprenticeSorcerer.JohannApprenticeSorcererPlayTopEffect",
    AsThough::PlayThen(can_cast, mark_cast_this_turn),
)];

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: once each turn, you may cast an instant or sorcery spell from the top of your
/// library (must have a castable mana cost, matching `spellAbility.getManaCosts().isEmpty()`).
/// Tracks per-turn usage in `game.static_amounts` keyed by `(cx.source, game.static_at(cx.source))`; cleanup clears
/// permanent static entries at end of turn, matching `OnceEachTurnCastWatcher`.
fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Library || game.player(seat).library.first() != Some(&id) {
        return None;
    }
    if !(face.is(CardType::Instant) || face.is(CardType::Sorcery)) || face.cost.unpayable {
        return None;
    }
    let used = cx.left(game, 0);
    if seat < 31 && (used & (1i32 << seat)) != 0 {
        return None;
    }
    Some(PlayWay::default())
}

/// Records that `controller` cast a spell this turn using this Johann, Apprentice Sorcerer.
fn mark_cast_this_turn(
    game: &mut Game,
    _d: &mut dyn Decider,
    source: ObjId,
    controller: Seat,
    _spell: ObjId,
) -> Option<()> {
    if controller < 31 {
        let key = (source, game.static_at(source));
        let bit = 1i32 << controller;
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(e) => e.2 |= bit,
            None => game.static_amounts.push((key.0, key.1, bit)),
        }
    }
    Some(())
}
