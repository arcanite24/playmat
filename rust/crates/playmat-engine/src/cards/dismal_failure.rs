//! Dismal Failure: "Counter target spell. Its controller discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DismalFailure.DismalFailureEffect", apply)];

/// Counters target spell, then has its controller discard a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let ctrl = game.obj(spell).controller;
    if game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    discard(game, d, ctrl, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
