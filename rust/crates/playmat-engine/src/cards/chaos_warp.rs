//! Chaos Warp: "The owner of target permanent shuffles it into their library..."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ChaosWarp.ChaosWarpShuffleIntoLibraryEffect", apply),
    Handler::effect("ChaosWarp.ChaosWarpRevealEffect", reveal),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let owner = game.obj(perm).owner;
    to_library(game, perm, true);
    let mut library = game.player(owner).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    Some(())
}

/// Reveals the top card of the shuffled permanent's owner's library; puts it onto the battlefield if it is a
/// permanent card.
fn reveal(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(Target::Obj(perm)) = cx.item.targets.first().and_then(|g| g.first()).copied() else {
        return Some(());
    };
    let owner = game.obj(perm).owner;
    let Some(&top) = game.player(owner).library.first() else {
        return Some(());
    };
    let src = cx.source_id();
    let cur_zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: cur_zcc,
        paren: false,
        cards: vec![(top, Zone::Library)],
    });
    if log::kept(game) {
        let msg = format!("{} reveals {}", log::player(owner), log::object(game, top));
        log::inform(game, msg);
    }
    if game.obj(top).def.is_permanent_card() {
        put_onto_battlefield(game, d, top, owner);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
