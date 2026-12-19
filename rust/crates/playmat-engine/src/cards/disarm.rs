//! Disarm: "Unattach all Equipment from target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Disarm.DisarmEffect", apply)];

/// Unattaches every Equipment permanent currently attached to the target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let equipment: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|p| game.attached(*p) == Some(creature) && game.has_subtype(*p, "Equipment"))
        .collect();
    for eq in equipment {
        game.obj_mut(eq).attached_to = None;
    }
    Some(())
}
