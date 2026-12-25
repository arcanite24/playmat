//! The Hunger Tide Rises: "IV - Sacrifice any number of creatures. Search your library and/or graveyard for a
//! creature card with mana value less than or equal to the number of creatures sacrificed this way and put it onto
//! the battlefield. If you search your library this way, shuffle."

use super::*;
use crate::card::{Cmp, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("TheHungerTideRises.HungerTideSacrificeSearchEffect", apply)];

/// Lets the controller sacrifice any number of creatures, then searches their library and/or graveyard for a
/// creature card with mana value at most the number sacrificed and puts it onto the battlefield (shuffling if the
/// library was searched).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Creature)
        })
        .collect();
    let mut amount = 0i32;
    if !creatures.is_empty() {
        let rule = item_rule(game, cx.item);
        let chosen = choose_cards(game, d, you, &creatures, &creatures, 0, usize::MAX, &rule)?;
        for perm in chosen {
            if game.obj(perm).zone != Zone::Battlefield {
                continue;
            }
            let zcc = game.obj(perm).zcc;
            sacrifice(game, perm);
            if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != zcc {
                amount += 1;
            }
        }
    }
    let filter = Filter(vec![Pred::Type { t: CardType::Creature }, Pred::Mv { cmp: Cmp::OrLess, n: amount }]);
    let mut found_card: Option<ObjId> = None;
    let mut need_shuffle = false;
    if choose_use(game, d, you, "Search your library for a creature card?")? {
        let found = search_library(game, d, you, &filter, 0, 1, src)?;
        found_card = found.first().copied();
        need_shuffle = true;
    }
    if found_card.is_none() && choose_use(game, d, you, "Search your graveyard for a creature card?")? {
        let gy_matching: Vec<ObjId> = game
            .player(you)
            .graveyard
            .iter()
            .copied()
            .filter(|&c| game.filter_matches(&filter, you, Some(src), c))
            .collect();
        if !gy_matching.is_empty() {
            let chosen = choose_cards(game, d, you, &gy_matching, &gy_matching, 0, 1, "creature card")?;
            found_card = chosen.first().copied();
        }
    }
    if let Some(card) = found_card {
        put_onto_battlefield(game, d, card, you);
        if d.stopped() {
            return None;
        }
    }
    if need_shuffle {
        let mut library = std::mem::take(&mut game.player_mut(you).library);
        game.rng.shuffle(&mut library);
        game.player_mut(you).library = library;
    }
    Some(())
}
