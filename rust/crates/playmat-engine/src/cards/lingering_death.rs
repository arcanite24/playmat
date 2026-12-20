//! Lingering Death: "Enchant creature. At the beginning of the end step of enchanted creature's controller, that
//! player sacrifices that creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "LingeringDeath.LingeringDeathAbility",
        "new BeginningOfEndStepTriggeredAbility(TargetController.CONTROLLER_ATTACHED_TO, new SacrificeAttached(), false)",
        any_batch,
    ),
    Handler::effect("LingeringDeath.SacrificeAttached", apply),
];

/// Has the enchanted creature's controller sacrifice it, using last-known attachment if the Aura left in response.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let aura = game.obj(cx.source_id());
    let on = if aura.zone == Zone::Battlefield { aura.attached_to } else { aura.lki_attached_to };
    if let Some((target, zcc)) = on {
        let obj = game.obj(target);
        if obj.zone == Zone::Battlefield && obj.zcc == zcc {
            sacrifice(game, target);
        }
    }
    Some(())
}
