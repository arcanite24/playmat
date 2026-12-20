//! Prohibit: "Counter target spell if its mana value is 2 or less. If this spell was kicked, counter that spell if its
//! mana value is 4 or less instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Prohibit.ProhibitEffect", apply)];

/// Counters the targeted spell if its mana value is at most 2 (or 4 if Prohibit was kicked).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let spell = cx.obj(0)?;
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let x = game.stack.iter().rev().find(|i| i.card == spell && i.ability.is_none()).map_or(0, |i| i.x);
    let cost = &game.obj(spell).def.cost;
    let mv = cost.mana_value() as i32 + x * cost.x as i32;
    let limit = if cx.item.kicked { 4 } else { 2 };
    if mv <= limit && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
