//! Defy Death: "Return target creature card from your graveyard to the battlefield. If it's an Angel, put two +1/+1
//! counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DefyDeath.DefyDeathEffect", apply)];

/// Puts two +1/+1 counters on the returned permanent if it is on the battlefield and is an Angel.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(permanent) = cx.obj(0) else { return Some(()) };
    if game.obj(permanent).zone == Zone::Battlefield && game.has_subtype(permanent, "Angel") {
        put_counters(game, permanent, "+1/+1", 2, cx.controller());
    }
    Some(())
}
