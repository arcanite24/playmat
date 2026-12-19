//! Electrosiphon: "Counter target spell. You get an amount of {E} equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Electrosiphon.ElectrosiphonEffect", apply)];

/// Counters the target spell if able, then gives the controller energy counters equal to the spell's mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    if game.obj(spell).zone != Zone::Stack {
        return Some(());
    }
    let mv = game.obj(spell).def.mana_value() as i32
        + game
            .stack
            .iter()
            .find(|i| i.card == spell && i.ability.is_none())
            .map_or(0, |i| i.x * game.obj(spell).def.cost.x as i32);
    if !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.item.card, cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    if mv > 0 {
        add_energy(game, cx.controller(), mv);
    }
    Some(())
}
