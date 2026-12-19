//! True Polymorph: "Target artifact or creature becomes a copy of another target artifact or creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TruePolymorph.TruePolymorphEffect", apply)];

/// Makes the first target (still on the battlefield) a permanent copy of the second target (or its last known
/// battlefield state).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(to) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(to).zone != Zone::Battlefield {
        return Some(());
    }
    let Some(Target::Obj(from)) = cx.item.targets.get(1).and_then(|t| t.first()) else {
        return Some(());
    };
    let from = *from;
    if game.obj(from).zone != Zone::Battlefield && !game.short_lki.contains(&from) {
        return Some(());
    }
    let copy = game.obj(from).lki_def.clone().unwrap_or_else(|| game.obj(from).copiable());
    let old = game.obj(to).def.clone();
    for t in Arc::make_mut(&mut game.stack).iter_mut().chain(game.pending.iter_mut()) {
        if t.card == to && t.ability.is_some() && t.def.is_none() {
            t.def = Some(old.clone());
        }
    }
    let ob = game.obj_mut(to);
    if ob.printed_def.is_none() {
        ob.printed_def = Some(old);
    }
    ob.copied_def = Some(copy.clone());
    ob.def = copy;
    Some(())
}
