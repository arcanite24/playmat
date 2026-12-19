//! Horrid Shadowspinner: "Whenever Horrid Shadowspinner attacks, you may draw cards equal to its power. If you do,
//! discard that many cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HorridShadowspinner.HorridShadowspinnerEffect", apply)];

/// Draws cards equal to Horrid Shadowspinner's power (using LKI if it left the battlefield), then discards that many.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let src = cx.source_id();
    let power = if game.obj(src).zone == Zone::Battlefield {
        game.power_toughness(src).0
    } else {
        cx.item.lki_power.unwrap_or_else(|| game.obj(src).def.power)
    }
    .max(0);
    draw(game, controller, power as usize);
    if power > 0 {
        discard(game, d, controller, power);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
