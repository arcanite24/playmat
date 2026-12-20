//! Illumination: "Counter target artifact or enchantment spell. Its controller gains life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Illumination.IlluminationEffect", apply)];

/// After `CounterTargetEffect` has run, the targeted spell's controller gains life equal to its mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(spell) = cx.obj(0) else { return Some(()) };
    let o = game.obj(spell);
    let ctrl = o.controller;
    let mv = o.def.mana_value() as i32;
    if mv > 0 {
        gain_life(game, ctrl, mv);
    }
    Some(())
}
