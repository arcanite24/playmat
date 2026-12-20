//! Paradigm Shift: "Exile all cards from your library. Then shuffle your graveyard into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ParadigmShift.ParadigmShiftExileLibraryEffect", apply)];

/// Exiles every card from the controller's library, moves every card from their graveyard into their library, and
/// shuffles their library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let lib: Vec<ObjId> = game.player(you).library.clone();
    for c in lib {
        game.move_to(c, Zone::Exile);
    }
    let gy: Vec<ObjId> = game.player(you).graveyard.clone();
    for c in gy {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
