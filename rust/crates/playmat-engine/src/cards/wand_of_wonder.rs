//! Wand of Wonder: "{4}, {T}: Roll a d20. Each opponent exiles cards from the top of their library until they exile an
//! instant or sorcery card, then shuffles the rest into their library. You may cast up to X instant and/or sorcery
//! spells from among cards exiled this way without paying their mana costs."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("WandOfWonder.WandOfWonderEffect", apply).args(&["int"])];

/// Each opponent exiles from the top of their library until an instant or sorcery card is exiled, puts the rest on
/// the bottom in a random order and shuffles their library, then the controller may cast up to X instant or sorcery
/// spells from among those cards without paying their mana costs.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let max = cx.arg_int(0).unwrap_or(0).max(0) as usize;
    let mut to_cast = Vec::new();
    let mut rest = Vec::new();
    for opp in game.opponents_of(you) {
        let lib: Vec<ObjId> = game.player(opp).library.clone();
        for card in lib {
            game.move_to(card, Zone::Exile);
            if game.obj(card).is(CardType::Instant) || game.obj(card).is(CardType::Sorcery) {
                to_cast.push(card);
                break;
            } else {
                rest.push(card);
            }
        }
        let still_rest: Vec<ObjId> = rest.iter().copied().filter(|&c| game.obj(c).zone == Zone::Exile).collect();
        if !put_on_library(game, d, opp, &still_rest, false, false) {
            return None;
        }
        let mut library = std::mem::take(&mut game.player_mut(opp).library);
        game.rng.shuffle(&mut library);
        game.player_mut(opp).library = library;
        rest.clear();
    }
    if max == 0 {
        return Some(());
    }
    cast_up_to_free_instant_or_sorcery(game, d, cx, you, to_cast, max)
}

/// Mirrors `CardUtil.castMultipleWithAttributeForFree` bounded by `max` and restricted to instant or sorcery cards.
fn cast_up_to_free_instant_or_sorcery(
    game: &mut Game,
    d: &mut dyn Decider,
    cx: &EffectCx,
    you: Seat,
    mut cards: Vec<ObjId>,
    max: usize,
) -> Option<()> {
    let max_cast = cards.len().min(max);
    let mut cast_count = 0;
    cards.retain(|&c| game.obj(c).zone != Zone::Stack);
    let castable = |game: &Game, cards: &[ObjId]| -> Vec<ObjId> {
        cards
            .iter()
            .copied()
            .filter(|&c| game.obj(c).is(CardType::Instant) || game.obj(c).is(CardType::Sorcery))
            .collect()
    };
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
        // `CardUtil.castMultipleWithAttributeForFree`: `if (maxSpells == 1) { castSpellWithAttributesForFree(...); return; }`
        if max == 1 {
            break;
        }
        cards.retain(|&c| game.obj(c).zone != Zone::Stack);
        if cards.is_empty() || castable(game, &cards).is_empty() {
            break;
        }
        if cast {
            cast_count += 1;
            if cast_count >= max_cast {
                break;
            }
        } else {
            let message = format!("You can cast {} more spells for free. Continue casting?", max_cast - cast_count);
            if !choose_use(game, d, you, &message)? {
                break;
            }
        }
    }
    Some(())
}
