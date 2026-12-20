//! Pyrogoyf: "Whenever Pyrogoyf or another Lhurgoyf creature you control enters, that creature deals damage equal to
//! its power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Pyrogoyf.PyrogoyfEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(entering) = cx.item.entering else { return Some(()) };
    let Some(target) = cx.target(0) else { return Some(()) };
    let power = game.power_toughness(entering).0;
    deal_damage(game, entering, target, power, false);
    Some(())
}
