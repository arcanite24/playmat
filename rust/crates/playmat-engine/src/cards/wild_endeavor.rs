//! Wild Endeavor: "Roll two d4 and choose one result. Create a number of 3/3 green Beast creature tokens equal to
//! that result. Then search your library for a number of basic land cards equal to the other result, put them onto
//! the battlefield tapped, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WildEndeavor.WildEndeavorEffect", apply)
    .tokens(&["BeastToken"])
    .filters(&["StaticFilters.FILTER_CARD_BASIC_LAND"])];

/// Rolls two d4, lets the controller assign one result to Beast tokens and the other to searched basic lands
/// entering tapped, then shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let first_result = roll_die(game, you, 4, src);
    let second_result = roll_die(game, you, 4, src);
    let (token_n, land_n) = if first_result != second_result {
        let msg = format!(
            "Choose the amount of 3/3 green Beast creature tokens (Yes: {first_result}, No: {second_result}). The other number is the amount of basic lands you search from your library and put on the battlefield tapped."
        );
        if choose_use(game, d, you, &msg)? {
            (first_result, second_result)
        } else {
            (second_result, first_result)
        }
    } else {
        (second_result, first_result)
    };
    if let Some(token) = cx.tokens.first() {
        if token_n > 0 {
            cx.create_tokens(game, d, token, token_n);
            if d.stopped() {
                return None;
            }
        }
    }
    let filter = cx.filters.first()?.clone();
    let found = search_library(game, d, you, &filter, 0, land_n.max(0) as usize, src)?;
    if !found.is_empty() && !put_cards(game, d, you, &found, crate::card::PutCards::BattlefieldTapped) {
        return None;
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
