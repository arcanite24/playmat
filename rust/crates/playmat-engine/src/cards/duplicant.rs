//! Duplicant: "Imprint: When Duplicant enters, you may exile target nontoken creature. As long as a card exiled with
//! Duplicant is a creature card, Duplicant has the power, toughness, and creature types of the last creature card
//! exiled with it. It's still a Shapeshifter."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Duplicant.DuplicantExileTargetEffect", apply)];

/// Exiles the targeted nontoken creature and links it to Duplicant via `exiled_with` (imprint).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield || !cx.source_on_battlefield(game) {
        return Some(());
    }
    game.move_to(target, Zone::Exile);
    if game.obj(target).zone == Zone::Exile {
        game.obj_mut(target).exiled_with = Some(cx.source);
    }
    Some(())
}
