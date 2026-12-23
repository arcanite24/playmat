//! Yavimaya Dryad: "When Yavimaya Dryad enters, you may search your library for a Forest card, put it onto the
//! battlefield tapped under target player's control, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("YavimayaDryad.YavimayaDryadEffect", apply).args(&["library_target"])];

/// Searches the controller's library for a Forest card, puts it onto the battlefield tapped under the targeted
/// player's control, and shuffles.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target_player) = cx.player(0) else { return Some(()) };
    let Some(filter) = cx.filters.first() else { return Some(()) };
    let found = search_library(game, d, you, filter, 0, 1, cx.source_id())?;
    if let Some(&card) = found.first() {
        if game.obj(card).zone == Zone::Library {
            if !put_cards(game, d, target_player, &[card], crate::card::PutCards::BattlefieldTapped) {
                return None;
            }
        }
    }
    let mut lib = game.player(you).library.clone();
    game.rng.shuffle(&mut lib);
    game.player_mut(you).library = lib;
    Some(())
}
