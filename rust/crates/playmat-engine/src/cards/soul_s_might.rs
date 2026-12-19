//! Soul's Might: "Put X +1/+1 counters on target creature, where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SoulsMight.SoulsMightEffect", apply)];

/// Puts +1/+1 counters on the target creature equal to its power if its power is positive.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(perm).0;
    if power > 0 {
        add_counters_by(game, perm, "+1/+1", power, Some(cx.controller()));
    }
    Some(())
}
