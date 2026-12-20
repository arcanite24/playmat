//! Tizerus Charger: "Escape-{4}{B}, Exile five other cards from your graveyard. Tizerus Charger escapes with your
//! choice of a +1/+1 counter or a flying counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TizerusCharger.TizerusChargerEffect", apply)];

/// As it enters, if it escaped, asks the controller to choose a +1/+1 counter or a flying counter.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let id = cx.source_id();
    if !game.obj(id).escaped {
        return Some(());
    }
    let counter_name = if choose_use(game, d, cx.controller(), "Choose +1/+1 or flying")? {
        "+1/+1"
    } else {
        "flying"
    };
    add_entering_counters_by(game, id, counter_name, 1, Some(cx.controller()));
    Some(())
}
