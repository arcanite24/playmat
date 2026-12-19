//! Betray: "Target creature an opponent controls deals damage to its controller equal to that creature's power."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Betray.BetrayEffect", apply)];

/// Target creature deals damage equal to its power to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = game.obj(creature).controller;
    let (power, _) = game.power_toughness(creature);
    deal_damage(game, creature, Target::Player(controller), power, false);
    Some(())
}
