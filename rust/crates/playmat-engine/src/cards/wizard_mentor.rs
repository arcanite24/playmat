//! Wizard Mentor: "{T}: Return Wizard Mentor and target creature you control to their owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WizardMentor.WizardMentorEffect", apply)];

/// Returns Wizard Mentor (if still on the battlefield) and the target creature to their owners' hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let mut to_bounce: Vec<ObjId> = Vec::new();
    if cx.source_on_battlefield(game) {
        to_bounce.push(cx.source_id());
    }
    if let Some(target) = cx.obj(0) {
        if game.obj(target).zone == Zone::Battlefield && !to_bounce.contains(&target) {
            to_bounce.push(target);
        }
    }
    for id in to_bounce {
        game.move_to(id, Zone::Hand);
    }
    Some(())
}
