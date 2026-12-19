//! Eriette, the Beguiler: "Lifelink. Whenever an Aura you control becomes attached to a nonland permanent an opponent
//! controls with mana value less than or equal to that Aura's mana value, gain control of that permanent for as long as
//! that Aura is attached to it."

use super::*;
use crate::state::{ControlChange, ControlUntil};

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "ErietteTheBeguiler.ErietteTheBeguilerTriggeredAbility",
        "new AttachedTriggeredAbility(new ErietteTheBeguilerEffect(), TargetController.YOU)",
        check_attached,
    ),
    Handler::effect("ErietteTheBeguiler.ErietteTheBeguilerEffect", gain_control),
];

/// Checks whether an Aura controlled by the trigger's controller became attached to a nonland permanent controlled by
/// an opponent with mana value less than or equal to that Aura's mana value.
/// No intervening-if clause: when resolving, returns true and `gain_control` checks if the Aura is still attached.
fn check_attached(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(aura) = item.entering else { return false };
    let Some(Target::Obj(perm)) = item.targets.first().and_then(|g| g.first()) else { return false };
    let a = game.obj(aura);
    let p = game.obj(*perm);
    if a.zone != Zone::Battlefield || p.zone != Zone::Battlefield {
        return false;
    }
    a.controller == item.controller
        && game.has_subtype(aura, "Aura")
        && !game.has_type(*perm, CardType::Land)
        && p.controller != item.controller
        && a.def.mana_value() >= p.def.mana_value()
}

/// Gains control of the targeted permanent for as long as the triggering Aura remains attached to it.
fn gain_control(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(aura) = cx.item.entering else { return Some(()) };
    let Some(perm) = cx.obj(0) else { return Some(()) };
    let a = game.obj(aura);
    let p = game.obj(perm);
    if a.zone != Zone::Battlefield || p.zone != Zone::Battlefield {
        return Some(());
    }
    if game.attached(aura) != Some(perm) {
        return Some(());
    }
    let aura_zcc = a.zcc;
    let perm_zcc = p.zcc;
    let before = p.controller;
    game.control_changes.push(ControlChange {
        target: perm,
        zcc: perm_zcc,
        to: you,
        before,
        until: ControlUntil::Attached(aura, aura_zcc),
    });
    if before != you {
        set_controller(game, perm, you);
    }
    Some(())
}
