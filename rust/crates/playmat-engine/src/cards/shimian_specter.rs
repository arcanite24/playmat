//! Shimian Specter: "Whenever Shimian Specter deals combat damage to a player, that player reveals their hand. You
//! choose a nonland card from it. Search that player's graveyard, hand, and library for all cards with the same name
//! as that card and exile them. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShimianSpecter.ShimianSpecterEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let hand = game.player(target_player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    if log::kept(game) {
        let names: Vec<String> = hand.iter().map(|&c| game.obj(c).name().to_string()).collect();
        log::inform(game, format!("{} reveals hand: {}", log::player(target_player), names.join(", ")));
    }
    let nonlands: Vec<ObjId> = hand.iter().copied().filter(|&c| !game.has_type(c, CardType::Land)).collect();
    if nonlands.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &hand, &nonlands, 1, 1, "nonland card")?;
    let Some(&picked) = chosen.first() else {
        return Some(());
    };
    let card_name = game.obj(picked).name().to_string();
    let gy_matches: Vec<ObjId> = game
        .player(target_player)
        .graveyard
        .iter()
        .copied()
        .filter(|&id| game.obj(id).name() == card_name)
        .collect();
    let gy_count = gy_matches.len();
    let gy_chosen = if gy_count == 0 {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, you, &gy_matches, gy_count, gy_count)?
    };
    for c in gy_chosen {
        game.move_to(c, Zone::Exile);
    }
    let hand_matches: Vec<ObjId> = game
        .player(target_player)
        .hand
        .iter()
        .copied()
        .filter(|&id| game.obj(id).name() == card_name)
        .collect();
    let hand_chosen = if hand_matches.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, you, &hand_matches, 0, hand_matches.len())?
    };
    for c in hand_chosen {
        game.move_to(c, Zone::Exile);
    }
    let lib_matches: Vec<ObjId> = if cards::cant_search_library(game, you, target_player, cx.source_id()) {
        Vec::new()
    } else {
        let limit = cards::search_limit(game, you, target_player);
        let lib = &game.player(target_player).library;
        let len = limit.map_or(lib.len(), |n| n.min(lib.len()));
        lib[..len].iter().copied().filter(|&id| game.obj(id).name() == card_name).collect()
    };
    let lib_chosen = if lib_matches.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds(game, d, you, &lib_matches, 0, lib_matches.len())?
    };
    for c in lib_chosen {
        game.move_to(c, Zone::Exile);
    }
    let mut library = std::mem::take(&mut game.player_mut(target_player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(target_player).library = library;
    Some(())
}
