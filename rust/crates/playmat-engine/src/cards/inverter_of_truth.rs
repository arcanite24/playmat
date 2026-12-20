//! Inverter of Truth: "Devoid. Flying. When Inverter of Truth enters the battlefield, exile all cards from your
//! library face down, then shuffle all cards from your graveyard into your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InverterOfTruth.InverterOfTruthEffect", apply)];

/// Exiles every card in the controller's library face down, then shuffles all cards from their graveyard into their
/// library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let library: Vec<ObjId> = game.player(you).library.clone();
    for c in library {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile {
            game.obj_mut(c).face_down = true;
        }
    }
    let graveyard: Vec<ObjId> = game.player(you).graveyard.clone();
    for c in graveyard {
        to_library(game, c, true);
    }
    let mut library = std::mem::take(&mut game.player_mut(you).library);
    game.rng.shuffle(&mut library);
    game.player_mut(you).library = library;
    Some(())
}
