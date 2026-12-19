//! Overwhelming Intellect: "Counter target creature spell. Draw cards equal to that spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("OverwhelmingIntellect.OverwhelmingIntellectEffect", apply)];

/// Counters the targeted creature spell (if possible) and draws cards equal to its mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let stack_x = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .map_or(0, |i| i.x);
    let mv = {
        let def = &game.obj(spell).def;
        (def.mana_value() as i32 + stack_x * def.cost.x as i32).max(0) as usize
    };
    let you = cx.controller();
    if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), you);
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    if mv > 0 {
        draw(game, you, mv);
    }
    Some(())
}
