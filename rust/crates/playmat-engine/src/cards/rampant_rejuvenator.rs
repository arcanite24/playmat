//! Rampant Rejuvenator: "When Rampant Rejuvenator dies, search your library for up to X basic land cards, where X is
//! Rampant Rejuvenator's power, put them onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RampantRejuvenator.RampantRejuvenatorEffect", apply)
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LANDS"])];

/// Searches for up to X basic land cards (X = last-known power), puts them onto the battlefield, then shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let [filter] = cx.filters else { return Some(()) };
    let you = cx.controller();
    let src = cx.source_id();
    let power = cx.item.lki_power.unwrap_or_else(|| game.power_toughness(src).0);
    let max = power.max(0) as usize;
    let found = search_library(game, d, you, filter, 0, max, src)?;
    if !found.is_empty() && !put_cards(game, d, you, &found, crate::card::PutCards::Battlefield) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
