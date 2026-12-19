//! Scarab of the Unseen: "Return all Auras attached to target permanent you own to their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ScarabOfTheUnseen.ScarabOfTheUnseenEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let auras: Vec<ObjId> = game.attachments(target).filter(|&a| game.has_subtype(a, "Aura")).collect();
    for aura in auras {
        if game.obj(aura).zone == Zone::Battlefield {
            game.move_to(aura, Zone::Hand);
        }
    }
    Some(())
}
