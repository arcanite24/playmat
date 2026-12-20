//! Maintenance Hangar: "At the beginning of your upkeep, remove an additional repair counter from each card in your
//! graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MaintenanceHangar.RemoveCounterMaintenanceHangarEffect", apply)];

/// Removes one repair counter from each card in your graveyard that has at least one repair counter.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let graveyard = game.player(cx.controller()).graveyard.clone();
    for card in graveyard {
        if game.obj(card).counter("repair") > 0 {
            game.obj_mut(card).add_counters("repair", -1);
            if game.obj(card).counter("repair") == 0 {
                let fired = game.triggers([card], |_, _, _, t| matches!(t, Trigger::RepairLastCounter));
                game.pending.extend(fired);
            }
        }
    }
    Some(())
}
