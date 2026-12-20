//! Kresh the Bloodbraided: "Whenever another creature dies, you may put X +1/+1 counters on Kresh the Bloodbraided,
//! where X is that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KreshTheBloodbraided.KreshTheBloodbraidedEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(died) = cx.obj(0) else { return Some(()) };
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let amount = game.obj(died).power_lki.unwrap_or_else(|| game.power_toughness(died).0);
    if amount > 0 {
        put_counters(game, cx.source_id(), "+1/+1", amount, cx.controller());
    }
    Some(())
}
