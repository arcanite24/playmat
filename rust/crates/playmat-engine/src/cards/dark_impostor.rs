//! Dark Impostor: "{4}{B}{B}: Exile target creature and put a +1/+1 counter on Dark Impostor."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DarkImpostor.DarkImpostorExileTargetEffect", apply)];

/// Exiles the targeted creature under Dark Impostor's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    game.move_to(perm, Zone::Exile);
    if game.obj(perm).zone == Zone::Exile {
        game.obj_mut(perm).exiled_with = Some(cx.source);
    }
    Some(())
}
