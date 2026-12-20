//! Reap Intellect: "Target opponent reveals their hand. You choose up to X nonland cards from it and exile them.
//! For each card exiled this way, search that player's graveyard, hand, and library for any number of cards with the
//! same name as that card and exile them. Then that player shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ReapIntellect.ReapIntellectEffect", apply)];

/// Reveals target opponent's hand, exiles up to X nonland cards chosen from it, then (if any were exiled) searches
/// that player's graveyard, hand, and library for any number of cards sharing a name with those exiled cards and
/// exiles them. Then that player shuffles their library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.player(0) else { return Some(()) };

    let hand = game.player(target).hand.clone();
    if !hand.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = hand.iter().map(|c| (*c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }

    let mut exiled_names: Vec<String> = Vec::new();
    let nonlands: Vec<ObjId> =
        hand.iter().copied().filter(|c| !game.obj(*c).is(CardType::Land)).collect();
    let max_from_hand = (cx.item.x.max(0) as usize).min(nonlands.len());
    if max_from_hand > 0 {
        let chosen = choose_cards(game, d, you, &hand, &nonlands, 0, max_from_hand, "up to X nonland cards")?;
        for c in chosen {
            let name = game.obj(c).def.name.clone();
            game.move_to(c, Zone::Exile);
            if game.obj(c).zone == Zone::Exile && !exiled_names.contains(&name) {
                exiled_names.push(name);
            }
        }
    }

    if !exiled_names.is_empty() {
        let matching = |g: &Game, zone: &[ObjId]| -> Vec<ObjId> {
            zone.iter().copied().filter(|c| exiled_names.iter().any(|n| g.obj(*c).def.name == *n)).collect()
        };

        // Graveyard
        let grave = game.player(target).graveyard.clone();
        let in_grave = matching(game, &grave);
        if !in_grave.is_empty() {
            let chosen = choose_cards(game, d, you, &grave, &in_grave, 0, in_grave.len(), "exile")?;
            for c in chosen {
                game.move_to(c, Zone::Exile);
            }
        }

        // Hand (card text searches graveyard, hand, and library; upstream XMage line 127 passes getGraveyard by typo)
        let cur_hand = game.player(target).hand.clone();
        let in_hand = matching(game, &cur_hand);
        if !in_hand.is_empty() {
            let chosen = choose_cards(game, d, you, &cur_hand, &in_hand, 0, in_hand.len(), "exile")?;
            for c in chosen {
                game.move_to(c, Zone::Exile);
            }
        }

        // Library
        if !cant_search_library(game, you, target, cx.source_id()) {
            let mut library = game.player(target).library.clone();
            if let Some(limit) = search_limit(game, you, target) {
                library.truncate(limit);
            }
            let in_library = matching(game, &library);
            if !in_library.is_empty() {
                let mut shown = library;
                shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
                game.searching = Some((shown.clone(), Vec::new()));
                let chosen = choose_cards(game, d, you, &shown, &in_library, 0, in_library.len(), "exile");
                game.searching = None;
                for c in chosen? {
                    game.move_to(c, Zone::Exile);
                }
            }
        }
    }

    let mut library = game.player(target).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(target).library = library;
    Some(())
}
