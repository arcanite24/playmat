//! Parallel Thoughts: "When Parallel Thoughts enters the battlefield, search your library for seven cards, exile them
//! in a face-down pile, and shuffle that pile. Then shuffle your library. If you would draw a card, you may instead
//! put the top card of the pile you exiled into your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ParallelThoughts.ParallelThoughtsSearchEffect", search_and_exile)
        .filters(&["new FilterCard()"]),
    Handler::replacement_d(
        "ParallelThoughts.ParallelThoughtsReplacementEffect",
        &[EventType::DrawCard],
        applies,
        replace_d,
    ),
];

fn search_and_exile(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else {
        return Some(());
    };
    let mut chosen = search_library(game, d, you, filter, 7, 7, cx.source_id())?;
    // Shuffle the exiled pile using the game RNG
    game.rng.shuffle(&mut chosen);
    for card in chosen {
        if game.obj(card).zone == Zone::Library {
            game.move_to(card, Zone::Exile);
            if game.obj(card).zone == Zone::Exile {
                let o = game.obj_mut(card);
                o.exiled_with = Some(cx.source);
                o.exiled_face_down = true;
                o.face_down = true;
            }
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller {
        return false;
    }
    let zcc = game.obj(cx.source).zcc;
    game.exile
        .iter()
        .any(|&id| game.obj(id).exiled_with == Some((cx.source, zcc)))
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let zcc = game.obj(cx.source).zcc;
    let Some(&top) = game
        .exile
        .iter()
        .find(|&&id| game.obj(id).exiled_with == Some((cx.source, zcc)))
    else {
        return Some(false);
    };
    if !choose_use(
        game,
        d,
        ev.player,
        "Draw a card from the pile you exiled instead of drawing from your library?",
    )? {
        return Some(false);
    }
    game.move_to(top, Zone::Hand);
    Some(true)
}
