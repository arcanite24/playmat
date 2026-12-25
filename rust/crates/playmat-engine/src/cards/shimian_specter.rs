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
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &nonlands, 1, 1, &rule)?;
    let Some(&picked) = chosen.first() else {
        return Some(());
    };
    let card_name = game.obj(picked).name().to_string();

    // Matches `SearchTargetGraveyardHandLibraryForCardNameAndExileEffect.applySearchAndExile`:
    // - Graveyard: only prompts when matching cards exist (required count = gy_count).
    // - Hand and Library: prompt whenever the zone is non-empty, even with 0 matches (min = 0).
    let choose_or_empty = |game: &mut Game,
                           d: &mut dyn Decider,
                           shown: &[ObjId],
                           matched: &[ObjId],
                           prompt: &str|
     -> Option<Vec<ObjId>> {
        if shown.is_empty() {
            return Some(Vec::new());
        }
        if !matched.is_empty() {
            return choose_cards(game, d, you, shown, matched, 0, matched.len(), prompt);
        }
        loop {
            match ask(game, d, you, &Query::Cards { objs: Vec::new(), required: false }) {
                Answer::Stop => return None,
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => return Some(Vec::new()),
            }
            if d.stopped() {
                return None;
            }
        }
    };

    let gy = game.player(target_player).graveyard.clone();
    let gy_matches: Vec<ObjId> = gy.iter().copied().filter(|&id| game.obj(id).name() == card_name).collect();
    let gy_count = gy_matches.len();
    if gy_count > 0 {
        let gy_chosen = choose_cards(game, d, you, &gy, &gy_matches, gy_count, gy_count, &rule)?;
        for c in gy_chosen {
            game.move_to(c, Zone::Exile);
        }
    }

    let cur_hand = game.player(target_player).hand.clone();
    let hand_matches: Vec<ObjId> = cur_hand.iter().copied().filter(|&id| game.obj(id).name() == card_name).collect();
    let hand_chosen = choose_or_empty(game, d, &cur_hand, &hand_matches, &rule)?;
    for c in hand_chosen {
        game.move_to(c, Zone::Exile);
    }

    let lib = game.player(target_player).library.clone();
    if !lib.is_empty() && !cards::cant_search_library(game, you, target_player, cx.source_id()) {
        let limit = cards::search_limit(game, you, target_player);
        let len = limit.map_or(lib.len(), |n| n.min(lib.len()));
        let mut shown = lib[..len].to_vec();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let lib_matches: Vec<ObjId> = shown.iter().copied().filter(|&id| game.obj(id).name() == card_name).collect();
        game.searching = Some((shown.clone(), Vec::new()));
        let lib_chosen = choose_or_empty(game, d, &shown, &lib_matches, &rule);
        game.searching = None;
        for c in lib_chosen? {
            game.move_to(c, Zone::Exile);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(target_player).library);
    game.rng.shuffle(&mut library);
    game.player_mut(target_player).library = library;
    Some(())
}
