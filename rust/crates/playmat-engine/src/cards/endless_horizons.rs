//! Endless Horizons: "When Endless Horizons enters, search your library for any number of Plains cards, exile them,
//! then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EndlessHorizons.EndlessHorizonsEffect", apply)];

/// Searches the controller's library for any number of Plains cards, exiles them linked to Endless Horizons, and
/// shuffles the library.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let (src, zcc) = cx.source;
    let filter = Filter::of(vec![Pred::Subtype { s: "Plains".into() }]);
    let found = search_library(game, d, you, &filter, 0, usize::MAX, src)?;
    for card in found {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.obj_mut(card).exiled_with = Some((src, zcc));
            game.exiled_for_source.push((src, zcc, card));
        }
    }
    shuffle_library(game, you);
    Some(())
}

fn shuffle_library(game: &mut Game, seat: Seat) {
    let mut library = game.player(seat).library.clone();
    game.rng.shuffle(&mut library);
    game.player_mut(seat).library = library;
}
