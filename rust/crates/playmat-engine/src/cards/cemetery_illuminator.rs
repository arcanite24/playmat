//! Cemetery Illuminator: "Whenever Cemetery Illuminator enters or attacks, exile a card from a graveyard.
//! You may look at the top card of your library any time. Once each turn, you may cast a spell from the top of your
//! library if it shares a card type with a card exiled with Cemetery Illuminator."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("CemeteryIlluminator.CemeteryIlluminatorExileEffect", apply),
    Handler::as_though(
        "CemeteryIlluminator.CemeteryIlluminatorPlayTopEffect",
        AsThough::PlayThen(play_top, mark_cast),
    ),
];

/// Choose a card from any graveyard (not targeted) and exile it into this permanent's exile zone
/// (`CardUtil.getExileZoneId(game, source.getSourceId(), source.getStackMomentSourceZCC())`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let can: Vec<ObjId> = (0..game.seats()).flat_map(|p| game.player(p).graveyard.clone()).collect();
    if can.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let Some(&card) = choose_cards(game, d, you, &can, &can, 1, 1, &rule)?.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        game.obj_mut(card).exiled_with = Some(cx.source);
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

/// `CAST_FROM_NOT_OWN_HAND_ZONE`: once each turn, you may cast a spell from the top of your library if it shares a
/// card type with a card exiled with this Cemetery Illuminator.
/// Uses `game.static_amounts` keyed by `(cx.source, game.static_at(cx.source))` as a per-seat bitmask; cleanup clears
/// entries for permanent statics at end of turn, matching `OnceEachTurnCastWatcher`.
fn play_top(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if seat != cx.controller || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let used = cx.left(game, 0);
    if seat < 31 && (used & (1i32 << seat)) != 0 {
        return None;
    }
    if game.obj(id).zone != Zone::Library || game.player(seat).library.first() != Some(&id) {
        return None;
    }
    if face.types.contains(&CardType::Land) || face.cost.is_empty() {
        return None;
    }
    let src = cx.source;
    let zcc = game.obj(src).zcc;
    let zone = (src, zcc);
    let shares = game.exile.iter().copied().any(|c| {
        let in_zone = game.obj(c).exiled_with == Some(zone)
            || game.exiled_for_source.iter().any(|&(s, z, o)| s == src && z == zcc && o == c);
        in_zone && face.types.iter().any(|t| game.obj(c).def.types.contains(t))
    });
    shares.then(PlayWay::default)
}

/// Records that `controller` cast a spell from the top of their library this turn via this Cemetery Illuminator.
fn mark_cast(game: &mut Game, _d: &mut dyn Decider, source: ObjId, controller: Seat, _spell: ObjId) -> Option<()> {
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
