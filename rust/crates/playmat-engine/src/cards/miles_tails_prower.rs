//! Miles "Tails" Prower: "Flash, flying. Whenever a Vehicle you control enters, draw a card if it has flying.
//! Otherwise, put a flying counter on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MilesTailsPrower.MilesTailsProwerEffect", apply)];

/// When a Vehicle you control enters, draws a card if it has flying; otherwise puts a flying counter on it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(vehicle) = cx.item.entering.or_else(|| cx.obj(0)) else { return Some(()) };
    if game.has_ability(vehicle, &AbilityDef::FlyingAbility) {
        dredge_or_draw(game, d, you, 1);
        if d.stopped() {
            return None;
        }
    } else if game.obj(vehicle).zone == Zone::Battlefield {
        add_counters_by(game, vehicle, "flying", 1, Some(you));
    }
    Some(())
}
