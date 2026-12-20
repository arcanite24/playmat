//! Mistveil Plains: "{W}, {T}: Put target card from your graveyard on the bottom of your library. Activate only if
//! you control two or more white permanents."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MistveilPlains.MistveilPlainsGraveyardToLibraryEffect", apply)];

/// Puts the targeted card from the graveyard on the bottom of its owner's library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(card) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(card).zone != Zone::Graveyard {
        return Some(());
    }
    to_library(game, card, false);
    Some(())
}
