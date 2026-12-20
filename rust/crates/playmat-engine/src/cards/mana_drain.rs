//! Mana Drain: "Counter target spell. At the beginning of your next main phase, add an amount of {C} equal to that
//! spell's mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ManaDrain.ManaDrainCounterEffect", apply)];

/// Counters the targeted spell if possible and schedules adding that much colorless mana at the next main phase.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(stack_item) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
        .cloned()
    else {
        return Some(());
    };
    let cost = &game.obj(spell).def.cost;
    let cmc = cost.mana_value().saturating_add((stack_item.x.max(0) as u32).saturating_mul(cost.x));
    if game.obj(spell).zone == Zone::Stack && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.item.card, cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    let effect = EffectDef::AddManaToManaPoolTargetControllerEffect {
        colored: [0; 5],
        colorless: cmc,
        until_end_of_turn: false,
    };
    next_main_delayed(
        game,
        cx.source,
        cx.controller(),
        vec![effect],
        format!("At the beginning of your next main phase, add {}.", "{C}".repeat(cmc as usize)),
        "next_main",
    );
    Some(())
}
