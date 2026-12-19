//! Traitor's Roar: "Tap target untapped creature. It deals damage equal to its power to its controller. Conspire"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TraitorsRoar.TraitorsRoarEffect", apply)];

/// Taps the target creature and has it deal damage equal to its power to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    tap_as(game, creature, false);
    let power = game.power_toughness(creature).0;
    let ctrl = game.obj(creature).controller;
    if power > 0 {
        deal_damage(game, creature, Target::Player(ctrl), power, false);
    }
    Some(())
}
