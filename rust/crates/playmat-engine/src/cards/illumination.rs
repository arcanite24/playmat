//! Illumination: "Counter target artifact or enchantment spell. Its controller gains life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Illumination.IlluminationEffect", apply)];

/// Matches Illumination.java: CounterTargetEffect has already removed counterable spells from the stack, so
/// IlluminationEffect's live stack lookup only finds the spell when it was not removed (e.g. uncounterable).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let Some((controller, mana_value)) = game
        .stack
        .iter()
        .rev()
        .find(|item| item.card == spell && item.ability.is_none() && item.delayed.is_none())
        .map(|item| {
            let cost = game.item_def(item).printed();
            (item.controller, cost.mana_value() as i32 + item.x * cost.x as i32)
        })
    else {
        return Some(());
    };
    gain_life(game, controller, mana_value);
    Some(())
}
