//! Rescue, Pepper Potts: "Flash. Flying. When Rescue enters, return up to one other target artifact or creature you
//! control to its owner's hand. If it was an artifact, put a +1/+1 counter on Rescue."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RescuePepperPotts.RescuePepperPottsEffect", apply)];

/// Returns the targeted permanent to its owner's hand, then puts a +1/+1 counter on Rescue if that permanent was an
/// artifact and Rescue is still on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let was_artifact = game.has_type(perm, CardType::Artifact);
    game.move_to(perm, Zone::Hand);
    if was_artifact && cx.source_on_battlefield(game) {
        add_counters_by(game, cx.source_id(), "+1/+1", 1, Some(cx.controller()));
    }
    Some(())
}
