//! Plargg and Nassari: "At the beginning of your upkeep, each player exiles cards from the top of their library until
//! they exile a nonland card. An opponent chooses a nonland card exiled this way. You may cast up to two spells from
//! among the other cards exiled this way without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PlarggAndNassari.PlarggAndNassariEffect", apply)];

/// Each living player in turn order from you exiles from the top until a nonland card; an opponent chooses one of the
/// exiled nonland cards to exclude; you may cast up to two spells from among the remaining exiled cards for free.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let mut cards: Vec<ObjId> = Vec::new();
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let library = game.player(p).library.clone();
        for c in library {
            cards.push(c);
            game.move_to(c, Zone::Exile);
            if !game.has_type(c, CardType::Land) {
                break;
            }
        }
    }
    cards.retain(|c| game.obj(*c).zone == Zone::Exile);
    if cards.is_empty() {
        return Some(());
    }

    // Match Java's `getOpponent`: pick the sole opponent automatically, otherwise prompt controller.
    let opponents: Vec<Seat> = (0..game.seats()).filter(|&p| p != you && !game.player(p).lost).collect();
    let opponent = match opponents.len() {
        0 => None,
        1 => Some(opponents[0]),
        _ => {
            let def = TargetDef::TargetOpponent;
            let rule = item_rule(game, cx.item);
            let chosen = choose_target(game, d, you, &def, Some(cx.source_id()), &rule, false)?;
            chosen.iter().find_map(|t| if let Target::Player(p) = t { Some(*p) } else { None })
        }
    };

    if let Some(opp) = opponent {
        let nonland: Vec<ObjId> = cards
            .iter()
            .copied()
            .filter(|c| game.obj(*c).zone == Zone::Exile && !game.has_type(*c, CardType::Land))
            .collect();
        if !nonland.is_empty() {
            // `TargetCardInExile` with min=1 and no `tryToAutoChoose`: explicit required card selection loop.
            let excluded = loop {
                match ask(game, d, opp, &Query::Cards { objs: nonland.clone(), required: true }) {
                    Answer::Obj(o) if nonland.contains(&o) => break o,
                    Answer::Stop => return None,
                    _ => {}
                }
                if d.stopped() {
                    return None;
                }
            };
            cards.retain(|c| *c != excluded);
        }
    }

    let castable = |game: &Game, cards: &[ObjId]| -> Vec<ObjId> {
        cards
            .iter()
            .copied()
            .filter(|c| game.obj(*c).zone == Zone::Exile && !game.obj(*c).is(CardType::Land))
            .collect()
    };

    let max = cards.len().min(2);
    let mut cast_count = 0;
    cards.retain(|c| game.obj(*c).zone == Zone::Exile);
    if castable(game, &cards).is_empty() {
        return Some(());
    }

    loop {
        let options = castable(game, &cards);
        let card = match options.len() {
            0 => None,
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
        cards.retain(|c| game.obj(*c).zone == Zone::Exile);
        if cards.is_empty() || castable(game, &cards).is_empty() {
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
    Some(())
}
