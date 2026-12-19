//! Corrupted Resolve: "Counter target spell if its controller is poisoned."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CorruptedResolve.CorruptedResolveEffect", apply)];

/// Counters the target spell if its controller has at least one poison counter.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let Some(ctrl) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).map(|i| i.controller)
    else {
        return Some(());
    };
    if poison(game, ctrl) > 0 && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
