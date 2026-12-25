//! Jaya Ballard emblem: "You may cast instant and sorcery spells from your graveyard. If a spell cast this way
//! would be put into a graveyard, exile it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though("JayaBallardEmblem.JayaBallardCastFromGraveyardEffect", AsThough::Play(play_from_gy)),
    Handler::replacement(
        "JayaBallardEmblem.JayaBallardReplacementEffect",
        &[EventType::ZoneChange],
        applies_exile,
        replace_exile,
    ),
];

fn play_from_gy(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller {
        return None;
    }
    let o = game.obj(id);
    if o.owner != seat || o.zone != Zone::Graveyard {
        return None;
    }
    if !(o.is(CardType::Instant) || o.is(CardType::Sorcery)) {
        return None;
    }
    Some(PlayWay { mana: Some(face.cost.clone()), costs: Vec::new() })
}

fn applies_exile(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::ZoneChange || ev.to != Some(Zone::Graveyard) {
        return false;
    }
    let Some(id) = ev.target else {
        return false;
    };
    let o = game.obj(id);
    if !(o.is(CardType::Instant) || o.is(CardType::Sorcery)) {
        return false;
    }
    game.watch.spells.iter().any(|s| s.card == id && s.from == Some(Zone::Graveyard))
}

fn replace_exile(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.to = Some(Zone::Exile);
    false
}
