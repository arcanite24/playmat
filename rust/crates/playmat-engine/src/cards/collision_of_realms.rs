//! Collision of Realms: "Each player shuffles all creatures they own into their library. Each player who shuffled
//! a nontoken creature into their library this way reveals cards from the top of their library until they reveal a
//! creature card, then puts that card onto the battlefield and the rest on the bottom of their library in a random
//! order."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CollisionOfRealms.CollisionOfRealmsEffect", apply)];

/// Matches XMage Java's exact behavior: shuffles each player's controlled creatures (not owned) into their library,
/// then each player who had a nontoken creature among them reveals until a creature card, puts it onto the
/// battlefield, and puts the remaining revealed cards on the bottom of their library without shuffling them.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let n = game.seats();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let mut eligible = Vec::new();
    for offset in 0..n {
        let p = (you + offset) % n;
        if game.player(p).lost {
            continue;
        }
        let permanents: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&id| game.obj(id).controller == p && game.has_type(id, CardType::Creature))
            .collect();
        let has_non_token = permanents.iter().any(|&id| !game.obj(id).token && game.has_type(id, CardType::Creature));
        let mut moved = Vec::new();
        for id in permanents {
            if game.obj(id).zone == Zone::Battlefield {
                moved.push(id);
            }
        }
        if !moved.is_empty() && !put_on_library(game, d, p, &moved, false, false) {
            return None;
        }
        let mut library = game.player(p).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
        if has_non_token {
            eligible.push(p);
        }
    }
    for p in eligible {
        let mut revealed = Vec::new();
        let mut creature = None;
        for c in game.player(p).library.clone() {
            revealed.push(c);
            if game.has_type(c, CardType::Creature) {
                creature = Some(c);
                break;
            }
        }
        if !revealed.is_empty() {
            let cards = revealed.iter().map(|&c| (c, Zone::Library)).collect();
            game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
        }
        if let Some(c) = creature {
            if game.obj(c).zone == Zone::Library {
                put_onto_battlefield(game, d, c, p);
                if d.stopped() {
                    return None;
                }
            }
        }
        let rest: Vec<ObjId> = revealed.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
        if !rest.is_empty() && !put_on_library(game, d, p, &rest, false, false) {
            return None;
        }
    }
    Some(())
}
