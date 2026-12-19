//! Inspirit, Flagship Vessel: "STATION 1+ At the beginning of combat on your turn, put your choice of a +1/+1 counter
//! or two charge counters on up to one other target artifact."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InspiritFlagshipVessel.InspiritFlagshipVesselEffect", apply)];

/// Asks the controller whether to put a +1/+1 counter or two charge counters on the targeted artifact.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let you = cx.controller();
    let msg = format!("Put a +1/+1 counter or two charge counters on {}?", log::object(game, perm));
    if choose_use(game, d, you, &msg)? {
        add_counters_by(game, perm, "+1/+1", 1, Some(you));
    } else {
        add_counters_by(game, perm, "charge", 2, Some(you));
    }
    Some(())
}
