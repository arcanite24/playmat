//! Living Armor: "{T}, Sacrifice Living Armor: Put X +0/+1 counters on target creature, where X is that creature's mana
//! value."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LivingArmor.LivingArmorEffect", apply)];

/// Puts +0/+1 counters equal to the target creature's mana value on it.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let amount = game.obj(creature).def.mana_value() as i32;
    if amount > 0 {
        put_counters(game, creature, "+0/+1", amount, cx.controller());
    }
    Some(())
}
