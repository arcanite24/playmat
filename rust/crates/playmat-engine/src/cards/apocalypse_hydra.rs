//! Apocalypse Hydra: "This creature enters with X +1/+1 counters on it. If X is 5 or more, it enters with an
//! additional X +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ApocalypseHydra.ApocalypseHydraEffect", apply)];

/// Adds X +1/+1 counters as it enters, or 2*X if X is 5 or more.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    let amount = cx.item.x;
    if amount > 0 {
        let total = if amount < 5 { amount } else { amount * 2 };
        add_entering_counters_by(game, id, "+1/+1", total, Some(cx.controller()));
    }
    Some(())
}
