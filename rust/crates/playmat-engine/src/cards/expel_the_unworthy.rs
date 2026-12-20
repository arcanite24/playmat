//! Expel the Unworthy: "Exile the chosen creature, then its controller gains life equal to its mana value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ExpelTheUnworthy.ExpelTheUnworthyEffect", apply)];

/// The targeted creature's controller gains life equal to its last known mana value.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    let ob = game.obj(target);
    let ctrl = ob.controller;
    let mv = ob.lki_def.as_ref().unwrap_or(&ob.def).mana_value() as i32;
    if mv > 0 {
        gain_life(game, ctrl, mv);
    }
    Some(())
}
