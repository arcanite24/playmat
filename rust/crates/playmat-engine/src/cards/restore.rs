//! Restore: "Put target land card from a graveyard onto the battlefield under your control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Restore.RestoreEffect", apply)];

/// Returns the targeted land card from a graveyard to the battlefield under the controller's control.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = cx.obj(0) else { return Some(()) };
    if game.obj(land).zone == Zone::Graveyard {
        put_onto_battlefield(game, d, land, cx.controller());
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
