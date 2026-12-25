//! Emergent Ultimatum: "Search your library for up to three monocolored cards with different names and exile them.
//! An opponent chooses one of those cards. Shuffle that card into your library. You may cast the other cards without
//! paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmergentUltimatum.EmergentUltimatumEffect", apply)];

/// Searches the controller's library for up to three monocolored cards with different names, exiles them, lets a
/// chosen opponent pick one to shuffle into the library, then lets the controller cast the remaining cards for free.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let searched = !cards::cant_search_library(game, you, you, src);
    let mut chosen: Vec<ObjId> = Vec::new();

    if searched {
        let mut library = game.player(you).library.clone();
        if let Some(limit) = cards::search_limit(game, you, you) {
            library.truncate(limit);
        }
        let mut shown = library.clone();
        shown.sort_by(|a, b| game.obj(*a).name().cmp(game.obj(*b).name()));
        game.searching = Some((shown, Vec::new()));
        let eligible_left = |game: &Game, chosen: &[ObjId]| -> Vec<ObjId> {
            library
                .iter()
                .copied()
                .filter(|&c| {
                    !chosen.contains(&c)
                        && game.colors(c).len() == 1
                        && !chosen.iter().any(|&x| game.obj(x).name() == game.obj(c).name())
                })
                .collect()
        };
        loop {
            let left = eligible_left(game, &chosen);
            let prev_progress = game.target_progress.take();
            game.target_progress = Some(crate::state::TargetProgress {
                chosen_players: Vec::new(),
                chosen_objs: chosen.clone(),
                can_done: true,
            });
            let answer = ask(game, d, you, &Query::Cards { objs: left.clone(), required: false });
            game.target_progress = prev_progress;
            match answer {
                Answer::Obj(o) if chosen.contains(&o) => chosen.retain(|c| *c != o),
                Answer::Obj(o) if left.contains(&o) => {
                    chosen.push(o);
                    if chosen.len() >= 3 || eligible_left(game, &chosen).is_empty() {
                        break;
                    }
                }
                Answer::Stop => {
                    game.searching = None;
                    return None;
                }
                Answer::Obj(_) | Answer::Player(_) | Answer::Unknown => {}
                _ => break,
            }
            if d.stopped() {
                game.searching = None;
                return None;
            }
        }
        game.searching = None;
        let sources = game.trigger_sources();
        let fired = game.triggers(sources, |_, _, p, t| matches!(t, Trigger::OpponentSearchesLibrary) && p != you);
        game.pending.extend(fired);
    }

    for &c in &chosen {
        game.move_to(c, Zone::Exile);
    }
    let mut exiled: Vec<ObjId> = chosen.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();

    if exiled.is_empty() {
        if searched {
            shuffle_library(game, you);
        }
        return Some(());
    }

    let opponents: Vec<Seat> = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).collect();
    if opponents.is_empty() {
        if searched {
            shuffle_library(game, you);
        }
        return Some(());
    }

    // TargetOpponent().withNotTarget(true): asks even when there is only one opponent.
    let opponent = loop {
        match ask(game, d, you, &Query::Target { players: opponents.clone(), objs: Vec::new(), required: true }) {
            Answer::Player(p) if opponents.contains(&p) => break p,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };

    let to_shuffle =
        choose_cards(game, d, opponent, &exiled, &exiled, 1, 1, "choose a card to shuffle into its owner's library")?
            .first()
            .copied();

    if let Some(card) = to_shuffle {
        to_library(game, card, false);
        shuffle_library(game, you);
        exiled.retain(|&c| c != card);
    }

    // CardUtil.castMultipleWithAttributeForFree over the remaining exiled cards.
    let max = exiled.len();
    let mut cast_count = 0;
    exiled.retain(|&c| game.obj(c).zone == Zone::Exile);
    if !exiled.is_empty() {
        loop {
            let options: Vec<ObjId> = exiled
                .iter()
                .copied()
                .filter(|&c| game.obj(c).zone == Zone::Exile && !game.obj(c).is(CardType::Land))
                .collect();
            if options.is_empty() {
                break;
            }
            let card = match options.len() {
                1 => Some(options[0]),
                _ => {
                    let rule = item_rule(game, cx.item);
                    choose_cards(game, d, you, &options, &options, 0, 1, &rule)?.first().copied()
                }
            };
            let mut cast = false;
            if let Some(card) = card {
                let message = format!("Cast spell without paying its mana cost ({})?", log::object(game, card));
                if choose_use(game, d, you, &message)? {
                    cast = cast_allowed_with(game, d, you, card, true);
                    if d.stopped() {
                        return None;
                    }
                }
            }
            exiled.retain(|&c| game.obj(c).zone == Zone::Exile);
            if exiled.is_empty() {
                break;
            }
            if cast {
                cast_count += 1;
                if cast_count >= max {
                    break;
                }
            } else {
                let message = format!("You can cast {} more spells for free. Continue casting?", max - cast_count);
                if !choose_use(game, d, you, &message)? {
                    break;
                }
            }
        }
    }
    Some(())
}
