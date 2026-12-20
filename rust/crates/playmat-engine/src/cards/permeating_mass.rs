//! Permeating Mass: "Whenever Permeating Mass deals combat damage to a creature, that creature becomes a copy of
//! Permeating Mass."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PermeatingMass.PermeatingMassEffect", apply)];

/// `game.copyPermanent(Duration.Custom, copyFrom, copyTo, ability, new EmptyCopyApplier())`:
/// the damaged creature becomes a copy of this permanent (or its last known characteristics if it left the battlefield).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(copy_to) = cx.obj(0) else { return Some(()) };
    if game.obj(copy_to).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let copy = if cx.source_on_battlefield(game) {
        game.obj(src).copiable()
    } else {
        let s = game.obj(src);
        s.lki_def.clone().unwrap_or_else(|| s.copiable())
    };
    let o = game.obj_mut(copy_to);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
