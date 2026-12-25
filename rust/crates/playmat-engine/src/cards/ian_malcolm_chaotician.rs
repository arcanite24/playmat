//! Ian Malcolm, Chaotician: "Whenever a player draws their second card each turn, that player exiles the top card of
//! their library. During each player's turn, that player may cast a spell from among the cards they don't own exiled
//! with Ian Malcolm, Chaotician, and mana of any type can be spent to cast it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("IanMalcolmChaotician.IanMalcolmChaoticianExileEffect", exile_top),
    Handler::as_though(
        "IanMalcolmChaotician.IanMalcolmChaoticianCastEffect",
        AsThough::PlayThen(can_cast, mark_cast),
    ),
    Handler::as_though(
        "IanMalcolmChaotician.IanMalcolmChaoticianManaEffect",
        AsThough::SpendManaAsAnyColor(any_mana),
    ),
];

fn exile_top(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else {
        return Some(());
    };
    let Some(&top) = game.player(player).library.first() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(top, Zone::Exile);
    if game.obj(top).zone == Zone::Exile {
        game.obj_mut(top).exiled_with = Some((src, zcc));
        game.exiled_for_source.push((src, zcc, top));
    }
    Some(())
}

fn can_cast(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId, face: &CardDef) -> Option<PlayWay> {
    if game.active != Some(seat) || game.obj(cx.source).zone != Zone::Battlefield {
        return None;
    }
    let used = cx.left(game, 0);
    if seat < 31 && (used & (1i32 << seat)) != 0 {
        return None;
    }
    let o = game.obj(id);
    if o.zone != Zone::Exile || o.owner == seat || face.types.contains(&CardType::Land) || face.cost.is_empty() {
        return None;
    }
    let zcc = game.obj(cx.source).zcc;
    let linked = o.exiled_with == Some((cx.source, zcc))
        || game.exiled_for_source.iter().any(|&(s, z, c)| s == cx.source && z == zcc && c == id);
    linked.then(PlayWay::default)
}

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

fn any_mana(game: &Game, cx: &StaticCx, seat: Seat, id: ObjId) -> bool {
    if game.active != Some(seat) || game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let used = cx.left(game, 0);
    if seat < 31 && (used & (1i32 << seat)) != 0 {
        return false;
    }
    let o = game.obj(id);
    let zcc = game.obj(cx.source).zcc;
    let linked = o.exiled_with == Some((cx.source, zcc))
        || game.exiled_for_source.iter().any(|&(s, z, c)| s == cx.source && z == zcc && c == id);
    linked && o.owner != seat
}
