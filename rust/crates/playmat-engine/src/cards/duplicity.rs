//! Duplicity: "When Duplicity enters, exile the top five cards of your library face down."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("Duplicity.DuplicityEffect", apply),
    Handler::effect("Duplicity.DuplicityExileHandEffect", exile_hand),
];

/// Exiles the top five cards of your library face down, linked to Duplicity via `exiled_with`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let cards: Vec<ObjId> = game.player(you).library.iter().take(5).copied().collect();
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            let o = game.obj_mut(c);
            o.exiled_with = Some(cx.source);
            o.face_down = true;
            o.exiled_face_down = true;
            game.exiled_for_source.push((cx.source.0, cx.source.1, c));
        }
    }
    Some(())
}

/// Optionally replaces the cards linked to Duplicity with the controller's hand.
fn exile_hand(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let linked: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&card| game.obj(card).exiled_with == Some(cx.source) && game.obj(card).owner == you)
        .collect();

    if hand.is_empty() {
        for card in linked {
            if game.obj(card).zone == Zone::Exile {
                game.move_to(card, Zone::Hand);
            }
        }
        return Some(());
    }

    if !choose_use(game, d, you, "Exile all cards from your hand with Duplicity?")? {
        return Some(());
    }

    for card in hand {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let obj = game.obj_mut(card);
            obj.exiled_with = Some(cx.source);
            obj.face_down = true;
            obj.exiled_face_down = true;
            game.exiled_for_source.push((cx.source.0, cx.source.1, card));
        }
    }

    for card in linked {
        if game.obj(card).zone == Zone::Exile {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
