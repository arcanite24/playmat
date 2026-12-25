//! Enormous Energy Blade: "Equipped creature gets +4/+0. Whenever Enormous Energy Blade becomes attached to a
//! creature, tap that creature. Equip {2}."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("EnormousEnergyBlade.EnormousEnergyBladeEffect", tap_attached)];

fn tap_attached(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx
        .obj(0)
        .or_else(|| game.obj(cx.source_id()).attached_to.map(|(id, _)| id));
    if let Some(id) = target {
        if game.obj(id).zone == Zone::Battlefield {
            game.obj_mut(id).tapped = true;
        }
    }
    Some(())
}
