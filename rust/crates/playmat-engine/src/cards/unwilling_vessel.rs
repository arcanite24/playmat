//! Unwilling Vessel: "When Unwilling Vessel dies, create an X/X blue Spirit creature token with flying, where X is the
//! number of counters on Unwilling Vessel."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("UnwillingVessel.UnwillingVesselEffect", apply).tokens(&["SpiritBlueToken"])];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let counters = if cx.source_on_battlefield(game) { &src.counters } else { &src.lki_counters };
    let count: i32 = counters.iter().map(|(_, n)| (*n).max(0)).sum();
    let e = EffectDef::CreateXXTokenEffect { token: cx.tokens[0].clone(), amount: Amount::Fixed(count) };
    cx.run_on(game, d, &[e], Vec::new());
    (!d.stopped()).then_some(())
}
