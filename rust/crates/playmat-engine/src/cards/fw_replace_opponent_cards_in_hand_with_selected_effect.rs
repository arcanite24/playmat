//! ReplaceOpponentCardsInHandWithSelectedEffect: target opponent puts the cards from their hand on top of their
//! library, you search their library for that many cards, they put those cards into their hand, then shuffle.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("ReplaceOpponentCardsInHandWithSelectedEffect", apply),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let Some(opp) = cx.player(0) else { return Some(()) };

    let hand: Vec<ObjId> = game.player(opp).hand.clone();
    let original_hand_size = hand.len();
    if original_hand_size == 0 {
        return Some(());
    }

    // Java calls putCardsOnTopOfLibrary(hand, game, source, false) (random order).
    if !put_on_library(game, d, opp, &hand, true, false) {
        return None;
    }

    if !cards::cant_search_library(game, you, opp, src) {
        let mut library = game.player(opp).library.clone();
        if let Some(n) = cards::search_limit(game, you, opp) {
            library.truncate(n);
        }
        let search_count = original_hand_size.min(library.len());
        let mut shown = library.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let chosen = choose_exact_cards(game, d, you, &library, search_count);
        game.searching = None;
        let chosen = chosen?;

        for card in chosen {
            game.move_to(card, Zone::Hand);
        }

        if opp != you {
            let sources = game.trigger_sources();
            let fired = game.triggers(sources, |_, _, seat, t| {
                matches!(t, Trigger::OpponentSearchesLibrary) && seat != you
            });
            game.pending.extend(fired);
        }
    }

    let mut library = game.player(opp).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(opp).library = library;
    Some(())
}

/// Prompts `seat` to select exactly `count` cards from `candidates` during a library search.
fn choose_exact_cards(
    game: &mut Game,
    d: &mut dyn Decider,
    seat: Seat,
    candidates: &[ObjId],
    count: usize,
) -> Option<Vec<ObjId>> {
    if count == 0 || candidates.is_empty() {
        return Some(Vec::new());
    }
    let mut chosen: Vec<ObjId> = Vec::new();
    while chosen.len() < count {
        if let Some((_, so_far)) = &mut game.searching {
            so_far.clone_from(&chosen);
        }
        let left: Vec<ObjId> = candidates.iter().copied().filter(|c| !chosen.contains(c)).collect();
        if left.is_empty() {
            break;
        }
        match ask(game, d, seat, &Query::Cards { objs: left.clone(), required: true }) {
            Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
            Answer::Obj(o) if left.contains(&o) => chosen.push(o),
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    }
    Some(chosen)
}
