//! Hog-Monkey Rampage: "Choose target creature you control and target creature an opponent controls. Put a +1/+1
//! counter on the creature you control if it has power 4 or greater. Then those creatures fight each other."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HogMonkeyRampage.HogMonkeyRampageEffect", apply)];

/// Puts a +1/+1 counter on the first targeted creature if its power is 4 or greater.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone == Zone::Battlefield && game.power_toughness(perm).0 >= 4 {
        add_counters_by(game, perm, "+1/+1", 1, Some(cx.controller()));
    }
    Some(())
}
