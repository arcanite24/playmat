//! Kess, Dissident Mage: "During each of your turns, you may cast an instant or sorcery card from your graveyard. If a
//! card cast this way would be put into your graveyard this turn, exile it instead."

use super::*;
use crate::card::CardType;

pub const HANDLERS: &[Handler] = &[
    Handler::as_though(
        "KessDissidentMage.KessDissidentMageCastFromGraveyardEffect",
        AsThough::PlayThen(can_cast, mark_cast),
    ),
    Handler::replacement(
        "KessDissidentMage.KessDissidentMageReplacementEffect",
        &[EventType::ZoneChange],
        exile_applies,
        exile_replace,
    ),
];

fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.active != Some(cx.controller) || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Graveyard || o.owner != cx.controller {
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

fn mark_cast(
    game: &mut Game,
    _d: &mut dyn Decider,
    source: ObjId,
    controller: Seat,
    spell: ObjId,
) -> Option<()> {
    if controller < 31 {
        let key = (source, game.static_at(source));
        let bit = 1i32 << controller;
        match game.static_amounts.iter_mut().find(|(o, t, _)| (*o, *t) == key) {
            Some(e) => e.2 |= bit,
            None => game.static_amounts.push((key.0, key.1, bit)),
        }
    }
    game.obj_mut(spell).marks.push("kess_exile".into());
    Some(())
}

fn exile_applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(target) = ev.target else { return false };
    ev.to == Some(Zone::Graveyard)
        && ev.player == cx.controller
        && game.obj(target).marks.iter().any(|m| m == "kess_exile")
}

fn exile_replace(game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(target) = ev.target {
        game.obj_mut(target).marks.retain(|m| m != "kess_exile");
    }
    ev.to = Some(Zone::Exile);
    false
}
