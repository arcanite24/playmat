//! Emergent Ultimatum: "Search your library for up to three monocolored cards with different names and exile them.
//! An opponent chooses one of those cards. Shuffle that card into your library. You may cast the other cards without
//! paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EmergentUltimatum.EmergentUltimatumEffect", apply)];

/// Searches the controller's library for up to three monocolored cards with different names, exiles them, lets a
/// chosen opponent pick one to shuffle into the library, then lets the controller cast the remaining cards for free.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library = game.player(you).library.clone();
    let mut chosen: Vec<ObjId> = Vec::new();
    let mut chosen_names: Vec<String> = Vec::new();

    for _ in 0..3 {
        let eligible: Vec<ObjId> = library
            .iter()
            .copied()
            .filter(|&c| game.colors(c).len() == 1 && !chosen_names.iter().any(|n| n == game.obj(c).name()))
            .collect();
        if eligible.is_empty() {
            break;
        }
        let picked = choose_cards_with(
            game,
            d,
            you,
            &library,
            &eligible,
            0,
            1,
            "search your library for a monocolored card with a different name",
            true,
        )?;
        let Some(&card) = picked.first() else {
            break;
        };
        chosen_names.push(game.obj(card).name().to_string());
        chosen.push(card);
    }

    for &c in &chosen {
        game.move_to(c, Zone::Exile);
    }
    let mut exiled: Vec<ObjId> = chosen.into_iter().filter(|&c| game.obj(c).zone == Zone::Exile).collect();

    if exiled.is_empty() {
        let mut lib = game.player(you).library.clone();
        game.rng.shuffle(&mut lib);
        game.player_mut(you).library = lib;
        return Some(());
    }

    let opponents: Vec<Seat> = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).collect();
    if opponents.is_empty() {
        let mut lib = game.player(you).library.clone();
        game.rng.shuffle(&mut lib);
        game.player_mut(you).library = lib;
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

    let to_shuffle = choose_cards(
        game,
        d,
        opponent,
        &exiled,
        &exiled,
        1,
        1,
        "choose a card to shuffle into its owner's library",
    )?
    .first()
    .copied();

    if let Some(card) = to_shuffle {
        to_library(game, card, false);
        let mut lib = game.player(you).library.clone();
        game.rng.shuffle(&mut lib);
        game.player_mut(you).library = lib;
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
                    cast = cast_free(game, d, you, card);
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
