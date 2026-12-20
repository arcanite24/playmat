//! In the Eye of Chaos: "Whenever a player casts an instant spell, counter it unless that player pays {X}, where X
//! is its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InTheEyeOfChaos.InTheEyeOfChaosEffect", apply)];

/// Counters the triggered instant spell unless its controller pays generic mana equal to its mana value.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let Some(payer) =
        game.stack.iter().find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none()).map(|i| i.controller)
    else {
        return Some(());
    };
    let mv = game.obj(spell).def.mana_value();
    let cost = crate::card::ManaCost::parse(&format!("{{{mv}}}")).ok()?;
    let paid = pay_mana(game, d, payer, &cost);
    if d.stopped() {
        return None;
    }
    if !paid && game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
