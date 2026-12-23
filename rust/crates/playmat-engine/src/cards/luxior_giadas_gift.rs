//! Luxior, Giada's Gift: "Equipped creature gets +1/+1 for each counter on it. Equipped permanent isn't a
//! planeswalker and is a creature in addition to its other types."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("LuxiorGiadasGift.LuxiorGiadasGiftValue", value),
    Handler::continuous("LuxiorGiadasGift.LuxiorGiadasGiftEffect", affects, Layer::SetCardTypes(set_card_types)),
];

/// Counts all counters on the permanent this Equipment is attached to.
fn value(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let o = game.obj(source);
    if o.zone != Zone::Battlefield {
        return 0;
    }
    let Some((attached, zcc)) = o.attached_to else { return 0 };
    let target = game.obj(attached);
    if target.zone != Zone::Battlefield || target.zcc != zcc {
        return 0;
    }
    target.counters.iter().map(|(_, n)| (*n).max(0)).sum()
}

/// Applies to the permanent this Equipment is attached to while both are on the battlefield.
fn affects(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield {
        return false;
    }
    src.attached_to.is_some_and(|(to, zcc)| to == id && game.obj(id).zone == Zone::Battlefield && game.obj(id).zcc == zcc)
}

/// Removes Planeswalker and adds Creature to the permanent's card types (layer 4).
fn set_card_types(game: &Game, _cx: &StaticCx, id: ObjId) -> Option<Vec<CardType>> {
    let mut types: Vec<CardType> =
        game.obj(id).def.types.iter().copied().filter(|&t| t != CardType::Planeswalker).collect();
    if !types.contains(&CardType::Creature) {
        types.push(CardType::Creature);
    }
    Some(types)
}
