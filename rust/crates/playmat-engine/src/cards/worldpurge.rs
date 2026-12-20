//! Worldpurge: "Return all permanents to their owners' hands. Each player chooses up to seven cards in their hand,
//! then shuffles the rest into their library. Each player loses all unspent mana."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Worldpurge.WorldpurgeEffect", apply)];

/// Returns all permanents to their owners' hands, has each living player choose up to seven cards to keep and shuffle
/// the rest into their library, then empties every player's mana pool.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let perms: Vec<ObjId> = game.battlefield.iter().copied().collect();
    for p in perms {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Hand);
        }
    }
    let seats = game.seats();
    for k in 0..seats {
        let p = (you + k) % seats;
        if game.player(p).lost {
            continue;
        }
        let hand = game.player(p).hand.clone();
        let max_keep = hand.len().min(7);
        let kept = choose_cards(game, d, p, &hand, &hand, 0, max_keep, "")?;
        let to_lib: Vec<ObjId> = hand.into_iter().filter(|c| !kept.contains(c)).collect();
        if !to_lib.is_empty() {
            for c in to_lib {
                to_library(game, c, true);
            }
            let mut library = std::mem::take(&mut game.player_mut(p).library);
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }
    for s in 0..seats {
        let pl = game.player_mut(s);
        pl.mana_pool = Mana::default();
        pl.conditional_pool.clear();
    }
    Some(())
}
