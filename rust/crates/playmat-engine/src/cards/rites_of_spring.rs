//! Rites of Spring: "Discard any number of cards. Search your library for up to that many basic land cards, reveal
//! those cards, and put them into your hand. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RitesOfSpring.RitesOfSpringEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Discards any number of cards, then if any were discarded searches for up to that many basic lands and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let hand = game.player(you).hand.clone();
    let chosen = if hand.is_empty() {
        Vec::new()
    } else {
        choose_cards_rounds_rule(game, d, you, &hand, 0, usize::MAX, "discard")?
    };
    for &c in &chosen {
        discard_card(game, you, c);
    }
    if chosen.is_empty() {
        return Some(());
    }
    game.discarded_cards();
    let num = chosen.len();
    let found = search_library(game, d, you, &cx.filters[0], num, num, cx.source_id())?;
    for c in found {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Hand);
        }
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
