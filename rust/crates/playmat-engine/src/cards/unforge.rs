//! Unforge: "Destroy target Equipment. If that Equipment was attached to a creature, Unforge deals 2 damage to that
//! creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Unforge.UnforgeEffect", apply)];

/// Deals 2 damage to the permanent that the targeted Equipment was attached to (using LKI if it was destroyed).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(equipment) = cx.obj(0) else {
        return Some(());
    };
    let eq = game.obj(equipment);
    let attached = if eq.zone == Zone::Battlefield { eq.attached_to } else { eq.lki_attached_to };
    if let Some((creature, zcc)) = attached {
        if game.obj(creature).zone == Zone::Battlefield && game.obj(creature).zcc == zcc {
            deal_damage(game, cx.source_id(), Target::Obj(creature), 2, false);
        }
    }
    Some(())
}
