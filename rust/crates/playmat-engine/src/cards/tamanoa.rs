//! Tamanoa: "Whenever a noncreature source you control deals damage, you gain that much life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Tamanoa.TamanoaDealsDamageTriggeredAbility",
    "new DealsDamageToAnyTriggeredAbility(Zone.BATTLEFIELD, new GainLifeEffect(SavedDamageValue.MUCH), new FilterObject(), SetTargetPointer.PERMANENT, false, false)",
    noncreature_you_control,
)];

/// Matches when the source of the damage batch is a noncreature object controlled by you (including spells on the stack
/// or just finishing resolution). Returns true on resolution since the trigger has no intervening-if clause.
fn noncreature_you_control(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(Target::Obj(source)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    if game.has_type(source, CardType::Creature) {
        return false;
    }
    let ctrl = game
        .resolving_controller
        .filter(|(id, _)| *id == source)
        .map(|(_, c)| c)
        .unwrap_or_else(|| {
            let o = game.obj(source);
            match o.zone {
                Zone::Stack => game
                    .stack
                    .iter()
                    .find(|i| i.card == source && i.ability.is_none())
                    .map_or(o.controller, |i| i.controller),
                _ => o.controller,
            }
        });
    ctrl == t.controller
}
