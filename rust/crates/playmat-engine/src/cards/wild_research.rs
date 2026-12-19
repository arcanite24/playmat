//! Wild Research: "{1}{W}: Search your library for an enchantment card and reveal that card. Put it into your hand,
//! then discard a card at random. Then shuffle. {1}{U}: Search your library for an instant card and reveal that card.
//! Put it into your hand, then discard a card at random. Then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildResearch.WildResearchEffect", apply).args(&["filter"])];

/// Searches the controller's library for a card matching the ability's filter, reveals it, puts it into hand,
/// discards a card at random, and shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(filter) = cx.filters.first() else {
        return Some(());
    };
    let src = cx.source_id();
    let chosen = search_library(game, d, you, filter, 0, 1, src)?;
    if let Some(&card) = chosen.first() {
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed {
            source: src,
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        game.move_to(card, Zone::Hand);
    }
    discard_at_random(game, you, 1);
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
