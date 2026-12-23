//! Gatewatch Beacon: "Whenever a planeswalker you control enters, if Gatewatch Beacon has loyalty counters on it, you
//! may move a loyalty counter from Gatewatch Beacon onto that planeswalker."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("GatewatchBeacon.GatewatchBeaconCondition", has_loyalty),
    Handler::effect("GatewatchBeacon.GatewatchBeaconMoveCounterEffect", apply),
];

fn has_loyalty(game: &Game, _you: Seat, src: ObjId) -> bool {
    game.obj(src).zone == Zone::Battlefield && game.obj(src).counter("loyalty") > 0
}

/// Moves one loyalty counter from Gatewatch Beacon onto the entering planeswalker if both remain on the battlefield
/// and Gatewatch Beacon has at least one loyalty counter.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let Some(entering) = cx.item.entering else {
        return Some(());
    };
    if !cx.source_on_battlefield(game) || game.obj(src).counter("loyalty") <= 0 {
        return Some(());
    }
    game.obj_mut(src).add_counters("loyalty", -1);
    if game.obj(entering).zone == Zone::Battlefield {
        add_counters_by(game, entering, "loyalty", 1, Some(cx.controller()));
    }
    Some(())
}
