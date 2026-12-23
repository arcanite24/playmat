//! Eternity Vessel: "Eternity Vessel enters the battlefield with X charge counters on it, where X is your life
//! total."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("EternityVessel.EternityVesselEffect", apply),
    Handler::effect("EternityVessel.EternityVesselEffect2", set_life_to_counters),
];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let amount = game.player(controller).life;
    if amount > 0 {
        add_entering_counters_by(game, cx.source_id(), "charge", amount, Some(controller));
    }
    Some(())
}

/// Sets your life total to the number of charge counters on Eternity Vessel.
fn set_life_to_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let count = game.obj(cx.source_id()).counter("charge");
    super::set_player_life_source_effect::set_life(game, cx.controller(), count);
    Some(())
}
