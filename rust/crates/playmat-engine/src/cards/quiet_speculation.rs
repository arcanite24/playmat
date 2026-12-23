//! Quiet Speculation: "Search target player's library for up to three cards with flashback and put them into that
//! player's graveyard. Then the player shuffles." (`SearchLibraryPutInGraveEffect`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect(
    "QuietSpeculation.SearchLibraryPutInGraveEffect",
    apply,
)
.args(&["library_target"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let source = cx.source_id();
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let (min, max) = cx
        .args
        .first()
        .and_then(|s| s.split_once(' '))
        .and_then(|(lo, hi)| Some((lo.parse::<usize>().ok()?, hi.parse::<usize>().ok()?)))
        .unwrap_or((0, 3));

    if !cards::cant_search_library(game, you, target_player, source) {
        let mut shown = game.player(target_player).library.clone();
        if let Some(limit) = cards::search_limit(game, you, target_player) {
            shown.truncate(limit);
        }
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        let eligible: Vec<ObjId> = shown
            .iter()
            .copied()
            .filter(|&c| game.filter_matches(filter, you, Some(source), c))
            .collect();
        game.searching = Some((shown, Vec::new()));
        let chosen = if eligible.is_empty() {
            Some(Vec::new())
        } else {
            choose_cards(
                game,
                d,
                you,
                &eligible,
                &eligible,
                min.min(eligible.len()),
                max.min(eligible.len()),
                "cards with flashback",
            )
        };
        game.searching = None;
        let chosen = chosen?;
        if !chosen.is_empty() {
            let zcc = game.obj(source).zcc;
            let shown_cards = chosen.iter().map(|&c| (c, Zone::Library)).collect();
            game.revealed.push(crate::state::Revealed { source, zcc, paren: false, cards: shown_cards });
            for card in chosen {
                if game.obj(card).zone == Zone::Library {
                    game.move_to(card, Zone::Graveyard);
                }
            }
        }
    }
    let mut lib = game.player(target_player).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(target_player).library = lib;
    Some(())
}
