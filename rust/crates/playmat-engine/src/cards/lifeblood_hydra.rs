//! Lifeblood Hydra: "When this creature dies, you gain life and draw cards equal to its power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LifebloodHydra.LifebloodHydraEffect", apply)];

/// Gains life and draws cards equal to the dying creature's last known power.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let power = cx.item.lki_power.unwrap_or_else(|| game.power_toughness(cx.source_id()).0);
    gain_life(game, you, power);
    if power > 0 {
        draw(game, you, power as usize);
    }
    Some(())
}
