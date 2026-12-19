//! Spikeshot Elder: "{1}{R}{R}: Spikeshot Elder deals damage equal to its power to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SpikeshotElder.SpikeshotElderEffect", apply)];

/// Deals damage equal to the source's power (or last known power if it left the battlefield) to the target.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.target(0) else { return Some(()) };
    let src = cx.source_id();
    let damage = if cx.source_on_battlefield(game) {
        game.power_toughness(src).0
    } else {
        cx.item.lki_power.unwrap_or_else(|| {
            let o = game.obj(src);
            o.lki_def.as_ref().unwrap_or(&o.def).power
        })
    };
    deal_damage(game, src, target, damage, false);
    Some(())
}
