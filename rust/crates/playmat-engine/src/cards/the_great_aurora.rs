//! The Great Aurora: "Each player shuffles all cards from their hand and all permanents they own into their library,
//! then draws that many cards. Each player may put any number of land cards from their hand onto the battlefield.
//! Exile The Great Aurora."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TheGreatAurora.TheGreatAuroraEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let seats = game.seats();
    let mut owned_by: Vec<Vec<ObjId>> = vec![Vec::new(); seats];
    for perm in game.battlefield.iter().copied() {
        owned_by[game.obj(perm).owner].push(perm);
    }

    let mut counts: Vec<(Seat, usize)> = Vec::with_capacity(seats);
    for k in 0..seats {
        let p = (you + k) % seats;
        let hand = game.player(p).hand.clone();
        let owned = &owned_by[p];
        let total = hand.len() + owned.len();
        counts.push((p, total));
        for c in hand {
            to_library(game, c, true);
        }
        for &perm in owned {
            if game.obj(perm).zone == Zone::Battlefield {
                to_library(game, perm, true);
            }
        }
        if total > 0 || !game.player(p).library.is_empty() {
            let mut library = game.player(p).library.clone();
            game.rng.shuffle(&mut library);
            game.player_mut(p).library = library;
        }
    }

    // Matches Java's `game.processAction()` so permanents that were on the battlefield won't trigger from draws or lands.
    state_based_actions(game);

    for (p, count) in counts {
        if count > 0 {
            draw(game, p, count);
        }
    }

    let mut to_battlefield: Vec<ObjId> = Vec::new();
    for k in 0..seats {
        let p = (you + k) % seats;
        let hand = game.player(p).hand.clone();
        let lands: Vec<ObjId> = hand.iter().copied().filter(|c| game.obj(*c).is(CardType::Land)).collect();
        if !lands.is_empty() {
            let chosen = choose_cards(
                game,
                d,
                p,
                &hand,
                &lands,
                0,
                lands.len(),
                "put any number of land cards from your hand onto the battlefield",
            )?;
            to_battlefield.extend(chosen);
        }
    }

    if !to_battlefield.is_empty() {
        game.entering_together = to_battlefield.clone();
        let pending_before = game.pending.len();
        for &c in &to_battlefield {
            if game.obj(c).zone == Zone::Hand {
                let owner = game.obj(c).owner;
                enter_battlefield(game, d, c, owner, false);
            }
        }
        game.entering_together.clear();
        if game.pending.len() > pending_before + 1 {
            let mut fired = game.pending.split_off(pending_before);
            let key = |g: &Game, t: &StackItem| {
                let event = t.entering.unwrap_or(t.card);
                let at = to_battlefield.iter().position(|c| *c == event).unwrap_or(to_battlefield.len());
                (at, g.trigger_key(t))
            };
            fired.sort_by_key(|t| key(game, t));
            game.pending.extend(fired);
        }
        if d.stopped() {
            return None;
        }
    }

    Some(())
}
