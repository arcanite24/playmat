//! Helldozer: "{B}{B}{B}, {T}: Destroy target land. If that land was nonbasic, untap Helldozer."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Helldozer.HelldozerEffect", apply)];

/// Destroys the targeted land and untaps this permanent if that land was nonbasic.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(land).zone != Zone::Battlefield {
        return Some(());
    }
    let was_nonbasic = !game.has_supertype(land, "BASIC");
    destroy(game, land);
    if was_nonbasic && cx.source_on_battlefield(game) {
        untap_permanent(game, cx.source_id());
    }
    Some(())
}
