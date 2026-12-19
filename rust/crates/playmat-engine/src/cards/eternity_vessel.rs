//! Eternity Vessel: "Eternity Vessel enters the battlefield with X charge counters on it, where X is your life
//! total."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EternityVessel.EternityVesselEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let amount = game.player(controller).life;
    if amount > 0 {
        add_entering_counters_by(game, cx.source_id(), "charge", amount, Some(controller));
    }
    Some(())
}
