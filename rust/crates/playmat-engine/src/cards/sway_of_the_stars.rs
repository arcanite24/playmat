//! Sway of the Stars: "Each player shuffles their hand, graveyard, and all permanents they own into their library,
//! then draws seven cards. Each player's life total becomes 7."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SwayOfTheStars.SwayOfTheStarsEffect", apply),
    Handler::effect("SetPlayerLifeAllEffect", set_all_life).args(&["int"]),
];

/// Sets each non-lost player's life total to the integer argument (in APNAP order starting with the controller).
fn set_all_life(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(to) = cx.arg_int(0) else {
        return Some(());
    };
    let you = cx.controller();
    let n = game.seats();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        super::set_player_life_source_effect::set_life(game, p, to);
    }
    Some(())
}

/// Moves each player's hand, graveyard, and active permanents they own into their library and shuffles when
/// permanents are moved in. (Drawing seven cards and setting life totals to 7 follow in the card definition.)
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        for c in hand {
            to_library(game, c, true);
        }
        let gy = game.player(p).graveyard.clone();
        for c in gy {
            to_library(game, c, true);
        }
        let to_lib: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| !game.obj(id).phased_out && game.obj(id).owner == p)
            .collect();
        if !to_lib.is_empty() {
            for c in to_lib {
                to_library(game, c, true);
            }
            let mut library = std::mem::take(&mut game.player_mut(p).library);
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }
    Some(())
}
