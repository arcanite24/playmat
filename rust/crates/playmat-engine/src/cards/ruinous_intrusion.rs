//! Ruinous Intrusion: "Exile target artifact or enchantment. Put X +1/+1 counters on target creature you control,
//! where X is the mana value of the permanent exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RuinousIntrusion.RuinousIntrusionEffect", apply)];

/// Exiles the targeted artifact or enchantment and puts +1/+1 counters equal to its mana value on the targeted
/// creature you control.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let mv = game.obj(perm).def.mana_value() as i32;
    game.move_to(perm, Zone::Exile);
    if mv < 1 {
        return Some(());
    }
    if let Some(creature) = cx.obj(1) {
        if game.obj(creature).zone == Zone::Battlefield {
            put_counters(game, creature, "+1/+1", mv, cx.controller());
        }
    }
    Some(())
}
