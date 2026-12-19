//! Delirium: "Tap target creature that player controls. That creature deals damage equal to its power to the player.
//! Prevent all combat damage that would be dealt to and dealt by the creature this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Delirium.DeliriumEffect", apply)];

/// The target creature deals damage equal to its power to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(creature) = cx.obj(0) else { return Some(()) };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    let amount = game.power_toughness(creature).0;
    let controller = game.obj(creature).controller;
    deal_damage(game, creature, Target::Player(controller), amount, false);
    Some(())
}
