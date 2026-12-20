//! Turtles Forever: "Search your library and/or outside the game for exactly four legendary creature cards you own
//! with different names, then reveal those cards. An opponent chooses two of them. Put the chosen cards into your
//! hand and shuffle the rest into your library."

use super::*;
use crate::card::{Filter, Pred, TargetDef};

pub const HANDLERS: &[Handler] = &[Handler::effect("TurtlesForever.TurtlesForeverEffect", apply)];

/// Searches library and then sideboard (`Zone::Outside`) for four legendary creature cards with different names.
/// If fewer than four are found, shuffles the library and stops. Otherwise reveals them, asks the controller to
/// choose an opponent (even when there is only one), has that opponent choose two cards to go to hand, and shuffles
/// the remaining two into the controller's library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let source = cx.source_id();
    let filter = Filter::of(vec![
        Pred::Supertype { s: "LEGENDARY".into() },
        Pred::Type { t: CardType::Creature },
    ]);
    let mut library_filter = filter.clone();
    library_filter.0.push(Pred::DifferentName);
    let found = search_library(game, d, you, &library_filter, 0, 4, source)?;
    let mut cards: Vec<ObjId> = found.into_iter().filter(|c| game.obj(*c).zone == Zone::Library).collect();

    let remaining = 4 - cards.len();
    if remaining > 0 {
        let filtered_sideboard: Vec<ObjId> = game
            .player(you)
            .outside
            .iter()
            .copied()
            .filter(|c| game.filter_matches(&filter, you, Some(source), *c))
            .collect();
        if !filtered_sideboard.is_empty() {
            let from_library = cards.clone();
            let mut chosen: Vec<ObjId> = Vec::new();
            while chosen.len() < remaining {
                let left: Vec<ObjId> = filtered_sideboard
                    .iter()
                    .copied()
                    .filter(|c| !chosen.contains(c) && game.obj(*c).zone == Zone::Outside)
                    .filter(|c| {
                        let name = game.obj(*c).name();
                        from_library.iter().chain(chosen.iter()).all(|o| game.obj(*o).name() != name)
                    })
                    .collect();
                if left.is_empty() {
                    break;
                }
                match ask(game, d, you, &Query::Cards { objs: left.clone(), required: false }) {
                    Answer::Obj(o) if left.contains(&o) => chosen.push(o),
                    Answer::Stop => return None,
                    Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                    _ => break,
                }
                if d.stopped() {
                    return None;
                }
            }
            cards.extend(chosen);
        }
    }

    if cards.len() != 4 {
        let mut library = game.player(you).library.clone();
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
        return Some(());
    }

    let zcc = cx.source.1;
    let revealed_cards = cards.iter().map(|c| (*c, game.obj(*c).zone)).collect();
    game.revealed.push(crate::state::Revealed { source, zcc, paren: false, cards: revealed_cards });

    let rule = item_rule(game, cx.item);
    let opponent = if game.opponents_of(you).iter().any(|p| !game.player(*p).lost) {
        let chosen = choose_target(game, d, you, &TargetDef::TargetOpponent, Some(source), &rule, false)?;
        match chosen.first().copied() {
            Some(Target::Player(p)) => Some(p),
            _ => None,
        }
    } else {
        None
    };

    let to_hand = match opponent {
        Some(p) => choose_cards(game, d, p, &cards, &cards, 2, 2, "2 cards to put into controller's hand")?,
        None => Vec::new(),
    };

    for c in &to_hand {
        game.move_to(*c, Zone::Hand);
    }
    for c in cards.iter().copied().filter(|c| !to_hand.contains(c)) {
        to_library(game, c, true);
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
