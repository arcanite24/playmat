//! Assembly Hall: "{4}, {T}: Reveal a creature card in your hand. Search your library for a card with the same
//! name as that card, reveal it, put it into your hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AssemblyHall.AssemblyHallEffect", apply)];

/// Reveal a creature card from hand, search your library for a card with the same name, reveal it, put it into
/// your hand, then shuffle.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let hand = game.player(you).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let creatures: Vec<ObjId> = hand.iter().copied().filter(|&c| game.obj(c).def.is(CardType::Creature)).collect();
    if creatures.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &hand, &creatures, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    let zcc = game.obj(src).zcc;
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    let name = game.obj(card).name().to_string();
    let filter = crate::card::Filter::of(vec![crate::card::Pred::Name { n: name }]);
    let found = search_library(game, d, you, &filter, 1, 1, src)?;
    let found: Vec<ObjId> = found.into_iter().filter(|&c| game.obj(c).zone == Zone::Library).collect();
    if !found.is_empty() {
        let cards = found.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards });
        if !put_cards(game, d, you, &found, crate::card::PutCards::Hand) {
            return None;
        }
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
