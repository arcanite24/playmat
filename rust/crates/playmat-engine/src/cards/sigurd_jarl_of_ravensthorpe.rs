//! Sigurd, Jarl of Ravensthorpe: "Vigilance, trample, lifelink. Boast -- {1}: Put a lore counter on target Saga you
//! control or remove one from it. Whenever you put a lore counter on a Saga you control, put a +1/+1 counter on up
//! to one other target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("SigurdJarlOfRavensthorpe.SigurdJarlOfRavensthorpeEffect", apply),
    Handler::trigger(
        "SigurdJarlOfRavensthorpe.SigurdJarlOfRavensthorpeTriggeredAbility",
        "new CounterAddedAllTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance()), CounterType.LORE, new FilterControlledPermanent(SubType.SAGA, \"Saga you control\"), TargetController.YOU)",
        any_batch,
    ),
];

/// Asks whether to add a lore counter to or remove one from the targeted Saga, then performs the choice.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let message = format!("Add a lore counter to {} or remove one?", log::object(game, target));
    if choose_use(game, d, you, &message)? {
        add_counters_by(game, target, "lore", 1, Some(you));
    } else {
        let obj = game.obj_mut(target);
        if let Some((_, count)) = obj.counters.iter_mut().find(|(k, _)| k == "lore") {
            *count -= 1;
        }
        obj.counters.retain(|(_, n)| *n > 0);
    }
    Some(())
}
