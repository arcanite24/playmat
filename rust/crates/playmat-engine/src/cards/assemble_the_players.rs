//! Assemble the Players: "You may look at the top card of your library any time. Once each turn, you may cast a
//! creature spell with power 2 or less from the top of your library."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "AssembleThePlayers.AssembleThePlayersPlayTopEffect",
    AsThough::PlayThen(can_play, on_cast),
)];

/// Allows the controller to cast the top card of their library once each turn if it is a creature spell with a mana
/// cost and power 2 or less.
fn can_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    if cx.left(game, -1) == game.turn as i32 {
        return None;
    }
    if game.player(seat).library.first().copied() != Some(id) {
        return None;
    }
    if face.cost == ManaCost::default() || !face.is(CardType::Creature) || face.power > 2 {
        return None;
    }
    Some(PlayWay::default())
}

/// Marks this Assemble the Players instance as having used its once-each-turn cast permission on the current turn.
fn on_cast(game: &mut Game, _d: &mut dyn Decider, source: ObjId, _controller: Seat, _spell: ObjId) -> Option<()> {
    let key = (source, game.static_at(source));
    let turn = game.turn as i32;
    match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
        Some(e) => e.2 = turn,
        None => game.static_amounts.push((key.0, key.1, turn)),
    }
    Some(())
}
