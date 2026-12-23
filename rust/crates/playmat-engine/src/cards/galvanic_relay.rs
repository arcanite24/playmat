//! Galvanic Relay: "Exile the top card of your library. During your next turn, you may play that card. Storm."

use super::*;
use crate::state::ResolvedStatic;

const MAY_PLAY: &str = "GalvanicRelay.GalvanicRelayMayPlayEffect";

pub const HANDLERS: &[Handler] = &[
    Handler::effect("GalvanicRelay.GalvanicRelayEffect", exile_and_allow),
    Handler::as_though(MAY_PLAY, AsThough::Play(may_play)),
];

fn exile_and_allow(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(&top) = game.player(you).library.first() else {
        return Some(());
    };
    game.move_to(top, Zone::Exile);
    if game.obj(top).zone != Zone::Exile {
        return Some(());
    }
    let zcc = game.obj(top).zcc;
    game.obj_mut(top).exiled_with = Some(cx.source);
    let effect: EffectDef = serde_json::from_value(serde_json::json!({
        "class": "CardStatic",
        "handler": MAY_PLAY,
        "args": [game.turn.to_string()],
    }))
    .ok()?;
    let ts = game.timestamp();
    game.card_statics.push(ResolvedStatic {
        effect,
        source: cx.source_id(),
        controller: you,
        timestamp: ts,
        targets: vec![(Target::Obj(top), zcc)],
        until_turn_of: Some(you),
        lasting: true,
    });
    Some(())
}

fn may_play(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(seat) {
        return None;
    }
    let cast_turn: u32 = cx.arg_int(0)?.max(0) as u32;
    if game.turn == cast_turn {
        return None;
    }
    if game.obj(id).zone == Zone::Exile && cx.target_obj(game, 0) == Some(id) {
        Some(PlayWay::default())
    } else {
        None
    }
}
