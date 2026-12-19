//! Airtight Alibi: "When Airtight Alibi enters the battlefield, untap enchanted creature. It gains hexproof until
//! end of turn. If it's suspected, it's no longer suspected."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("AirtightAlibi.AirtightAlibiBecomeSuspectedEffect", apply)];

/// Look up the enchanted permanent from the source (or its last known information if it left the battlefield), and
/// if it is suspected, make it no longer suspected.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let to = if src.zone == Zone::Battlefield && src.zcc == cx.source.1 {
        src.attached_to
    } else {
        src.lki_attached_to
    };
    let Some((o, zcc)) = to else { return Some(()) };
    if game.obj(o).zone == Zone::Battlefield && game.obj(o).zcc == zcc && game.obj(o).suspected() {
        game.obj_mut(o).set_suspected(false);
    }
    Some(())
}
