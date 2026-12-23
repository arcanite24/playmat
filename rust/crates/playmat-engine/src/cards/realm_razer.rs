//! Realm Razer: "When Realm Razer enters the battlefield, exile all lands."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RealmRazer.ExileAllEffect", apply),
    Handler::effect("RealmRazer.RealmRazerEffect", return_all),
];

/// Exiles all lands on the battlefield into Realm Razer's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let lands: Vec<ObjId> =
        game.battlefield.iter().copied().filter(|&p| game.has_type(p, CardType::Land)).collect();
    for land in lands {
        game.move_to(land, Zone::Exile);
        if game.obj(land).zone == Zone::Exile {
            game.obj_mut(land).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, land));
        }
    }
    Some(())
}

/// Returns all cards exiled with Realm Razer to the battlefield tapped under their owners' control.
fn return_all(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let mut cards: Vec<ObjId> = Vec::new();
    for &(s, z, c) in &game.exiled_for_source {
        if s == src && (z == zcc || z + 1 == zcc) && game.obj(c).zone == Zone::Exile {
            cards.push(c);
        }
    }
    for card in cards {
        if game.obj(card).zone == Zone::Exile {
            let owner = game.obj(card).owner;
            put_onto_battlefield(game, d, card, owner);
            if game.obj(card).zone == Zone::Battlefield {
                game.obj_mut(card).tapped = true;
            }
        }
    }
    Some(())
}
