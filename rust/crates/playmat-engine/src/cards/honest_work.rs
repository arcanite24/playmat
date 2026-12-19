//! Honest Work: "When this Aura enters, tap enchanted creature and remove all counters from it."
//! (Its static layer-changing effect `HonestWorkAbilityEffect` is a separate class.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HonestWork.HonestWorkCountersEffect", apply)];

/// Removes every counter from the permanent this Aura is (or was when it entered) attached to.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let o = game.attached(src).or_else(|| {
        let (to, zcc) = game.obj(src).lki_attached_to?;
        (game.obj(to).zone == Zone::Battlefield && game.obj(to).zcc == zcc).then_some(to)
    })?;
    let counters = game.obj(o).counters.clone();
    for (name, n) in counters {
        if n > 0 {
            game.obj_mut(o).add_counters(&name, -n);
        }
    }
    game.obj_mut(o).counters.retain(|(_, k)| *k > 0);
    Some(())
}
