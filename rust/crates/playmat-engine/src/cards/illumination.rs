//! Illumination: "Counter target artifact or enchantment spell. Its controller gains life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Illumination.IlluminationEffect", apply)];

/// After `CounterTargetEffect` has run, the targeted spell's controller gains life equal to its mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let stack_lki = game
        .stack
        .iter()
        .rev()
        .find(|item| item.card == spell && item.ability.is_none() && item.delayed.is_none())
        .map(|item| {
            let cost = game.item_def(item).printed();
            (item.controller, cost.mana_value() as i32 + item.x * cost.x as i32)
        });
    let Some((controller, mana_value)) = stack_lki.or(game.obj(spell).countered_spell_lki) else {
        return Some(());
    };
    gain_life(game, controller, mana_value);
    Some(())
}
