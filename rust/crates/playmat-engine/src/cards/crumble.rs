//! Crumble: "Destroy target artifact. It can't be regenerated. That artifact's controller gains life equal to its mana
//! value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Crumble.CrumbleEffect", apply)];

/// The target artifact's controller gains life equal to its mana value (using last known info after destruction).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(artifact) = cx.obj(0) else { return Some(()) };
    let mv = game.obj(artifact).def.mana_value() as i32;
    let controller = game.obj(artifact).controller;
    gain_life(game, controller, mv);
    Some(())
}
