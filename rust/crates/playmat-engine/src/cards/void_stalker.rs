//! Void Stalker: "{2}{U}, {T}: Put Void Stalker and target creature on top of their owners' libraries, then those
//! players shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VoidStalker.VoidStalkerEffect", apply)];

/// Puts the target creature and then Void Stalker (if still on the battlefield) on top of their owners' libraries,
/// then shuffles each affected owner's library in order.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.obj(0).filter(|&o| game.obj(o).zone == Zone::Battlefield);
    let self_perm = cx.source_on_battlefield(game).then_some(cx.source_id());
    let mut to_shuffle: Vec<Seat> = Vec::new();
    if let Some(t) = target {
        let owner = game.obj(t).owner;
        to_library(game, t, true);
        if !to_shuffle.contains(&owner) {
            to_shuffle.push(owner);
        }
    }
    if let Some(s) = self_perm {
        let owner = game.obj(s).owner;
        to_library(game, s, true);
        if !to_shuffle.contains(&owner) {
            to_shuffle.push(owner);
        }
    }
    for p in to_shuffle {
        let mut library = std::mem::take(&mut game.player_mut(p).library);
        game.rng.shuffle(&mut library);
        game.player_mut(p).library = library;
    }
    Some(())
}
