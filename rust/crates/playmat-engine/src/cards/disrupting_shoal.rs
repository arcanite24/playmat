//! Disrupting Shoal: "You may exile a blue card with mana value X from your hand rather than pay this spell's mana
//! cost. Counter target spell if its mana value is X."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DisruptingShoal.DisruptingShoalCounterTargetEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some(stack_item) = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == spell && i.ability.is_none() && i.delayed.is_none())
    else {
        return Some(());
    };
    let x_count = game.obj(spell).def.cost.x as i32;
    let spell_mv = game.obj(spell).def.mana_value() as i32 + x_count * stack_item.x;
    if spell_mv == cx.item.x && !cant_be_countered(game, spell) {
        note_countered(game, spell, cx.source_id(), cx.controller());
        Arc::make_mut(&mut game.stack).retain(|i| i.card != spell || i.ability.is_some() || i.delayed.is_some());
        game.move_to(spell, Zone::Graveyard);
    }
    Some(())
}
