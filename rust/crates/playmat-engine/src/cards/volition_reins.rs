//! Volition Reins: "When Volition Reins enters, if enchanted permanent is tapped, untap it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("VolitionReins.UntapVolitionReinsEffect", apply)];

/// Untaps the enchanted permanent if Volition Reins is still on the battlefield and that permanent is tapped.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    if let Some((perm, zcc)) = game.obj(src).attached_to {
        if game.obj(perm).zone == Zone::Battlefield && game.obj(perm).zcc == zcc && game.obj(perm).tapped {
            untap_permanent(game, perm);
        }
    }
    Some(())
}
