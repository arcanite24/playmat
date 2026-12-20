//! Hedonist's Trove: "When Hedonist's Trove enters the battlefield, exile all cards from target opponent's
//! graveyard. You may play land cards exiled by Hedonist's Trove. You may cast nonland cards exiled with Hedonist's
//! Trove. You can't cast more than one spell this way each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("HedonistsTrove.HedonistsTroveExileEffect", exile_graveyard),
    Handler::as_though("HedonistsTrove.HedonistsTrovePlayLandEffect", AsThough::Play(play_land)),
    Handler::as_though(
        "HedonistsTrove.HedonistsTroveCastNonlandCardsEffect",
        AsThough::PlayThen(cast_nonland, mark_cast_this_turn),
    ),
];

/// Exiles every card from target opponent's graveyard into this permanent's exile zone (`exiled_for_source`).
fn exile_graveyard(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let cards = game.player(opp).graveyard.clone();
    if cards.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, c));
        }
    }
    Some(())
}

fn exiled_with_trove(game: &Game, source: ObjId, card: ObjId) -> bool {
    let zcc = game.obj(source).zcc;
    game.obj(card).zone == Zone::Exile
        && game.exiled_for_source.iter().any(|(s, z, c)| *s == source && *z == zcc && *c == card)
}

/// `PLAY_FROM_NOT_OWN_HAND_ZONE`: you may play land cards exiled with this permanent.
fn play_land(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    (seat == cx.controller && game.has_type(id, CardType::Land) && exiled_with_trove(game, cx.source, id))
        .then(PlayWay::default)
}

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: you may cast one nonland spell per turn exiled with this permanent.
/// Uses `game.static_amounts` keyed by `(cx.source, game.static_at(cx.source))` as a per-seat bitmask; cleanup clears
/// entries for permanent statics at end of turn.
fn cast_nonland(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, _: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.has_type(id, CardType::Land) || !exiled_with_trove(game, cx.source, id) {
        return None;
    }
    let used = cx.left(game, 0);
    if seat < 31 && (used & (1i32 << seat)) != 0 {
        return None;
    }
    Some(PlayWay::default())
}

/// Records that `controller` cast a spell this turn via this Hedonist's Trove (`HedonistsTroveWatcher`).
fn mark_cast_this_turn(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, _spell: ObjId) -> Option<()> {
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
