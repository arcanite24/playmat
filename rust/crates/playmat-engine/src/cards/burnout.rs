//! Burnout: "Counter target instant spell if it's blue. Draw a card at the beginning of the next turn's upkeep."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Burnout.BurnoutCounterTargetEffect", apply)];

/// Counters the targeted instant spell if it is blue and counterable.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let on_stack = game.stack.iter().any(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none());
    if on_stack && game.colors(spell).contains(&Color::U) && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
