//! `PhaseOutAttachedEffect()`: "Enchanted creature phases out" (Vanishing).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhaseOutAttachedEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let attached = if cx.source_on_battlefield(game) {
        game.obj(src).attached_to
    } else {
        game.obj(src).lki_attached_to
    };
    let Some((to, zcc)) = attached else { return Some(()) };
    let obj = game.obj(to);
    if obj.zone == Zone::Battlefield && obj.zcc == zcc {
        phase_out(game, to);
    }
    Some(())
}
