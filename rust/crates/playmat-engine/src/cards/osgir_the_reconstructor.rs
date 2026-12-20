//! Osgir, the Reconstructor: "{X}, {T}, Exile an artifact card with mana value X from your graveyard: Create two
//! tokens that are copies of the exiled card. Activate only as a sorcery."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("OsgirTheReconstructor.OsgirTheReconstructorCreateArtifactTokensEffect", apply)];

/// Creates two tokens that are copies of the artifact card exiled to pay the activation cost.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(&card) = cx.item.cost_exiled.first() else {
        return Some(());
    };
    token_copy_modified(game, d, card, cx.controller(), 2, &|_| {});
    if d.stopped() {
        return None;
    }
    Some(())
}
