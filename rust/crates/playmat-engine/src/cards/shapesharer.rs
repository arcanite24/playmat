//! Shapesharer: "Changeling. {2}{U}: Target Shapeshifter becomes a copy of target creature until your next turn."

use super::*;
use crate::state::AnimatedUntil;

pub const HANDLERS: &[Handler] = &[Handler::effect("Shapesharer.ShapesharerEffect", apply)];

/// Makes the first target (a Shapeshifter still on the battlefield) a copy of the second target (or its last known
/// battlefield state) until the controller's next turn begins.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(to) = cx.obj(0) else {
        return Some(());
    };
    let Some(Target::Obj(from)) = cx.item.targets.get(1).and_then(|t| t.first()) else {
        return Some(());
    };
    let from = *from;
    if game.obj(to).zone != Zone::Battlefield
        || (game.obj(from).zone != Zone::Battlefield && !game.short_lki.contains(&from))
    {
        return Some(());
    }
    let copy = game.obj(from).lki_def.clone().unwrap_or_else(|| game.obj(from).copiable());
    let old_def = game.obj(to).def.clone();
    let zcc = game.obj(to).zcc;
    let ob = game.obj(to);
    game.animated_until_turn_of.push(AnimatedUntil {
        obj: to,
        zcc,
        until_turn_of: cx.controller(),
        def: old_def.clone(),
        printed_def: ob.printed_def.clone(),
        base_pt: ob.base_pt,
        base_pt_at: ob.base_pt_at,
    });
    let ob = game.obj_mut(to);
    if ob.printed_def.is_none() {
        ob.printed_def = Some(old_def);
    }
    ob.def = copy;
    Some(())
}
