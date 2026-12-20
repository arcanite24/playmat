//! Fate Transfer: "Move all counters from target creature onto another target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FateTransfer.FateTransferEffect", apply)];

/// Moves all counters from the first target creature onto the second target creature.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(from) = cx.obj(0) else { return Some(()) };
    let Some(to) = cx.obj(1) else { return Some(()) };
    if game.obj(from).zone != Zone::Battlefield || game.obj(to).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = cx.controller();
    let counters = game.obj(from).counters.clone();
    for (name, count) in counters {
        if count <= 0 {
            continue;
        }
        game.obj_mut(from).counters.retain(|(n, _)| n != &name);
        add_counters_by(game, to, &name, count, Some(controller));
    }
    Some(())
}
