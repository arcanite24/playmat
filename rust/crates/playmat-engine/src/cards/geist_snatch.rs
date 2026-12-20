//! Geist Snatch: "Counter target creature spell. Create a 1/1 blue Spirit creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("GeistSnatch.GeistSnatchCounterTargetEffect", apply).tokens(&["SpiritBlueToken"])];

/// Counters the targeted creature spell (if it can be countered), then creates a 1/1 blue Spirit token with flying.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if let Some(o) = cx.obj(0) {
        if game.obj(o).zone == Zone::Stack && !cant_be_countered(game, o) {
            note_countered(game, o, cx.source_id(), cx.controller());
            Arc::make_mut(&mut game.stack)
                .retain(|i| i.card != o || i.ability.is_some() || i.delayed.is_some());
            game.move_to(o, Zone::Graveyard);
        }
    }
    if let Some(token) = cx.tokens.first() {
        cx.create_tokens(game, d, token, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
