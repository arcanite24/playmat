//! Gomazoa: "{T}: Put Gomazoa and each creature it's blocking on top of their owners' libraries, then those players
//! shuffle their libraries."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Gomazoa.GomazoaEffect", apply)];

/// Moves Gomazoa (if still on the battlefield) and each creature it is blocking (or was blocking via LKI) onto the
/// top of their owners' libraries, then each of those owners shuffles their library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let mut permanents: Vec<ObjId> = Vec::new();
    let mut owners: Vec<Seat> = Vec::new();
    let push_owner = |owners: &mut Vec<Seat>, owner: Seat| {
        if !owners.contains(&owner) {
            owners.push(owner);
        }
    };
    if cx.source_on_battlefield(game) {
        permanents.push(src);
        push_owner(&mut owners, game.obj(src).owner);
        let blocking: Vec<ObjId> = game.obj(src).blocking.clone();
        for b in blocking {
            if game.obj(b).zone == Zone::Battlefield && !permanents.contains(&b) {
                permanents.push(b);
                push_owner(&mut owners, game.obj(b).owner);
            }
        }
    } else {
        for &(blocker, (attacker, azcc)) in &game.watch.blocks {
            if blocker == cx.source {
                let ao = game.obj(attacker);
                if ao.zone == Zone::Battlefield && ao.zcc == azcc && !permanents.contains(&attacker) {
                    permanents.push(attacker);
                    push_owner(&mut owners, ao.owner);
                }
            }
        }
    }
    for p in permanents {
        if game.obj(p).zone == Zone::Battlefield {
            to_library(game, p, true);
        }
    }
    for owner in owners {
        let mut library = game.player(owner).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(owner).library = library;
    }
    Some(())
}
