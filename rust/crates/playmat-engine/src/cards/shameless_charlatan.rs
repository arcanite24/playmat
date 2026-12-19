//! Shameless Charlatan: "Commander creatures you own have '{2}{U}: This creature becomes a copy of another target
//! creature.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ShamelessCharlatan.ShamelessCharlatanEffect", apply)];

/// Copies the targeted creature's copiable values onto the source permanent while it remains on the battlefield.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(of) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(of).zone != Zone::Battlefield {
        return Some(());
    }
    let src = cx.source_id();
    let old = game.obj(src).def.clone();
    let copy = game.obj(of).copiable();
    for t in Arc::make_mut(&mut game.stack).iter_mut().chain(game.pending.iter_mut()) {
        if t.card == src && t.ability.is_some() && t.def.is_none() {
            t.def = Some(old.clone());
        }
    }
    let o = game.obj_mut(src);
    if o.printed_def.is_none() {
        o.printed_def = Some(o.def.clone());
    }
    o.copied_def = Some(copy.clone());
    o.def = copy;
    Some(())
}
