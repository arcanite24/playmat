//! Reality Acid: "When Reality Acid leaves the battlefield, enchanted permanent's controller sacrifices it."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "RealityAcid.RealityAcidTriggeredAbility",
        "new LeavesBattlefieldTriggeredAbility(new RealityAcidSacrificeEffect(), $1) /* $0 */",
        any_batch,
    ),
    Handler::effect("RealityAcid.RealityAcidSacrificeEffect", sacrifice_enchanted),
];

/// Sacrifices the permanent Reality Acid was attached to as it last left the battlefield, if still there.
fn sacrifice_enchanted(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some((attached, zcc)) = game.obj(cx.source_id()).lki_attached_to else {
        return Some(());
    };
    if game.obj(attached).zone == Zone::Battlefield && game.obj(attached).zcc == zcc {
        sacrifice(game, attached);
    }
    Some(())
}
