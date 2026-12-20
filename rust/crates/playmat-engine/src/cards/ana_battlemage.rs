//! Ana Battlemage: "When this creature enters, if it was kicked with its {1}{B} kicker, tap target untapped creature
//! and that creature deals damage equal to its power to its controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AnaBattlemage.AnaBattlemageEffect", apply)];

/// Deals damage equal to the target creature's power to its controller, with the source matching XMage's
/// `controller.damage(targetCreature.getPower().getValue(), source.getSourceId(), source, game)`.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let power = game.power_toughness(target).0;
    let target_controller = game.obj(target).controller;
    if power > 0 {
        deal_damage(game, cx.source_id(), Target::Player(target_controller), power, false);
    }
    Some(())
}
