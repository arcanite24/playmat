//! Charismatic Conqueror: "Whenever an artifact or creature enters the battlefield untapped and under an opponent's
//! control, they may tap that permanent. If they don't, you create a 1/1 white Vampire creature token with lifelink."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("CharismaticConqueror.CharismaticConquerorEffect", apply).tokens(&["IxalanVampireToken"])];

/// Asks the entering permanent's controller whether to tap it; if it is tapped that way, does nothing further.
/// Otherwise creates a 1/1 white Vampire creature token with lifelink for the ability's controller.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(perm) = cx.obj(0).filter(|o| game.obj(*o).zone == Zone::Battlefield) {
        let obj = game.obj(perm);
        let opponent = obj.controller;
        if !obj.tapped {
            let message = format!("Tap {}", log::object(game, perm));
            if choose_use(game, d, opponent, &message)? {
                tap(game, perm);
                return Some(());
            }
        }
    }
    cx.create_tokens(game, d, &cx.tokens[0], 1);
    (!d.stopped()).then_some(())
}
