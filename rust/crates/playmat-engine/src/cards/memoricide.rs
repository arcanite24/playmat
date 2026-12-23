//! Memoricide: "Choose a nonland card name. Search target player's graveyard, hand, and library for any number
//! of cards with that name and exile them. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Memoricide.MemoricideEffect", apply)];

fn shuffle_library(game: &mut Game, seat: Seat) {
    let mut library = game.player(seat).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(seat).library = library;
}

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else { return Some(()) };
    let src = cx.source_id();
    let Some(name) = game.obj(src).chosen_name.clone().filter(|n| !n.is_empty()) else {
        return Some(());
    };
    let gy_hand: Vec<ObjId> = game
        .player(target)
        .graveyard
        .iter()
        .chain(game.player(target).hand.iter())
        .copied()
        .filter(|&c| game.obj(c).name() == name)
        .collect();
    if !gy_hand.is_empty() {
        let chosen = choose_cards(
            game,
            d,
            you,
            &gy_hand,
            &gy_hand,
            0,
            gy_hand.len(),
            "Choose cards to exile from graveyard and hand",
        )?;
        for c in chosen {
            game.move_to(c, Zone::Exile);
        }
    }
    if !cant_search_library(game, you, target, src) {
        let lib: Vec<ObjId> = game.player(target).library.clone();
        let matching: Vec<ObjId> = lib.iter().copied().filter(|&c| game.obj(c).name() == name).collect();
        if !matching.is_empty() {
            let chosen = choose_cards(
                game,
                d,
                you,
                &lib,
                &matching,
                0,
                matching.len(),
                "Choose cards to exile from library",
            )?;
            for c in chosen {
                game.move_to(c, Zone::Exile);
            }
        }
    }
    shuffle_library(game, target);
    Some(())
}
