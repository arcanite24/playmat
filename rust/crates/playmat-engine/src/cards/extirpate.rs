//! Extirpate: "Split second. Choose target card in a graveyard other than a basic land card. Search its owner's
//! graveyard, hand, and library for all cards with the same name as that card and exile them. Then that player
//! shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Extirpate.ExtirpateEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let name = game.obj(target).name().to_string();
    let owner = game.obj(target).owner;
    if name.is_empty() {
        return Some(());
    }
    let gy_matches: Vec<ObjId> = game
        .player(owner)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| game.obj(id).name() == name)
        .collect();
    for c in gy_matches {
        game.move_to(c, Zone::Exile);
    }
    let hand_matches: Vec<ObjId> = game
        .player(owner)
        .hand
        .iter()
        .copied()
        .filter(|&id| game.obj(id).name() == name)
        .collect();
    for c in hand_matches {
        game.move_to(c, Zone::Exile);
    }
    let lib_matches: Vec<ObjId> = if cards::cant_search_library(game, cx.controller(), owner, cx.source_id()) {
        Vec::new()
    } else {
        let limit = cards::search_limit(game, cx.controller(), owner);
        let lib = &game.player(owner).library;
        let len = limit.map_or(lib.len(), |n| n.min(lib.len()));
        lib[..len].iter().copied().filter(|&id| game.obj(id).name() == name).collect()
    };
    for c in lib_matches {
        game.move_to(c, Zone::Exile);
    }
    let mut library = std::mem::take(&mut game.player_mut(owner).library);
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    Some(())
}
