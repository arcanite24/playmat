//! Jaheira's Respite: "Search your library for up to X basic land cards, where X is the number of creatures
//! attacking you, put those cards onto the battlefield tapped, then shuffle. Prevent all combat damage that would be
//! dealt this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("JaheirasRespite.JaheirasRespiteEffect", apply)
        .filters(&["StaticFilters.FILTER_CARD_BASIC_LANDS"]),
];

/// Searches the controller's library for up to X basic land cards (X = creatures attacking you), puts them onto the
/// battlefield tapped, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let count = game
        .battlefield
        .iter()
        .filter(|&&o| game.has_type(o, CardType::Creature) && game.obj(o).attacking == Some(you))
        .count();
    if count == 0 {
        return Some(());
    }
    let chosen = search_library(game, d, you, &cx.filters[0], 0, count, cx.source_id())?;
    if !chosen.is_empty() && !put_cards(game, d, you, &chosen, crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let mut library = game.player(you).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
