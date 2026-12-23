//! Moonring Mirror: "Whenever you draw a card, exile the top card of your library face down."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MoonringMirror.MoonringMirrorExileEffect", apply),
    Handler::effect("MoonringMirror.MoonringMirrorEffect", swap_hand),
];

/// Exiles the top card of the controller's library face down into Moonring Mirror's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let (src, zcc) = cx.source;
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some((src, zcc));
        o.exiled_face_down = true;
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

/// Exiles all cards from the controller's hand face down, then puts all other cards they own exiled with Moonring
/// Mirror into their hand.
fn swap_hand(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let prev: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| game.obj(c).owner == you && game.obj(c).exiled_with == Some((src, zcc)))
        .collect();
    let hand = game.player(you).hand.clone();
    for card in hand {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.exiled_with = Some((src, zcc));
            o.exiled_face_down = true;
            game.exiled_for_source.push((src, zcc, card));
        }
    }
    for card in prev {
        if game.obj(card).zone == Zone::Exile {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
