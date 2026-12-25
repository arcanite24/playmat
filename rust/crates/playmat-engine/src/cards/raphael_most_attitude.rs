//! Raphael, Most Attitude: "Whenever Raphael attacks, until end of turn, you may play a card exiled with Raphael."

use super::*;

const PLAY_EFFECT: &str = "RaphaelMostAttitude.RaphaelMostAttitudeEffect";

pub const HANDLERS: &[Handler] = &[Handler::as_though(
    "RaphaelMostAttitude.RaphaelMostAttitudeEffect",
    AsThough::PlayThen(can_play_exiled, consume_permission),
)];

fn can_play_exiled(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(id).zone != Zone::Exile {
        return None;
    }
    if cx.left(game, 1) <= 0 {
        return None;
    }
    let zcc = game.obj(cx.source).zcc;
    let linked = game.exiled_for_source.iter().any(|(s, z, c)| *s == cx.source && *z == zcc && *c == id)
        || game.obj(id).exiled_with == Some((cx.source, zcc));
    linked.then(PlayWay::default)
}

fn consume_permission(
    game: &mut Game,
    _d: &mut dyn Decider,
    source: ObjId,
    controller: Seat,
    _card: ObjId,
) -> Option<()> {
    let found = game.card_statics.iter().find_map(|r| {
        if r.source == source
            && r.controller == controller
            && matches!(&r.effect, EffectDef::CardStatic { handler, .. } if handler.java() == PLAY_EFFECT)
        {
            let left = game
                .static_amounts
                .iter()
                .find(|(o, t, _)| *o == r.source && *t == r.timestamp)
                .map_or(1, |(_, _, n)| *n);
            if left > 0 {
                return Some((r.source, r.timestamp));
            }
        }
        None
    });
    if let Some((o, t)) = found {
        match game.static_amounts.iter_mut().find(|(id, ts, _)| *id == o && *ts == t) {
            Some(entry) => entry.2 = 0,
            None => game.static_amounts.push((o, t, 0)),
        }
    }
    Some(())
}
