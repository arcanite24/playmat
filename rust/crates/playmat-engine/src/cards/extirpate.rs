//! Extirpate: "Split second. Choose target card in a graveyard other than a basic land card. Search its owner's
//! graveyard, hand, and library for all cards with the same name as that card and exile them. Then that player
//! shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Extirpate.ExtirpateEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    let name = game.obj(target).name().to_string();
    let owner = game.obj(target).owner;
    if name.is_empty() {
        return Some(());
    }
    let gy_matches: Vec<ObjId> =
        game.player(owner).graveyard.iter().copied().filter(|&id| game.obj(id).name() == name).collect();
    let gy_count = gy_matches.len();
    let gy_chosen = if gy_count == 0 {
        Vec::new()
    } else {
        choose_cards_rounds_rule(game, d, cx.controller(), &gy_matches, gy_count, gy_count, "search")?
    };
    for c in gy_chosen {
        game.move_to(c, Zone::Exile);
    }
    let hand_matches: Vec<ObjId> =
        game.player(owner).hand.iter().copied().filter(|&id| game.obj(id).name() == name).collect();
    let hand_chosen = if hand_matches.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, cx.controller(), &hand_matches, 0, hand_matches.len())?
    };
    for c in hand_chosen {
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
    let lib_chosen = if lib_matches.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, cx.controller(), &lib_matches, 0, lib_matches.len())?
    };
    for c in lib_chosen {
        game.move_to(c, Zone::Exile);
    }
    let mut library = std::mem::take(&mut game.player_mut(owner).library);
    game.rng.shuffle(&mut library);
    game.player_mut(owner).library = library;
    Some(())
}
