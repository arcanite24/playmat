//! Rage Forger: "Whenever a creature you control with a +1/+1 counter on it attacks, you may have that creature deal
//! 1 damage to target player or planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RageForger.RageForgerDamageEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(attacker) = cx.item.entering else { return Some(()) };
    let Some(target) = cx.target(0) else { return Some(()) };
    deal_damage(game, attacker, target, 1, false);
    Some(())
}
