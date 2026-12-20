//! Dong Zhou, the Tyrant: "When Dong Zhou, the Tyrant enters the battlefield, target creature an opponent controls
//! deals damage equal to its power to that player."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DongZhouTheTyrant.DongZhouTheTyrantEffect", apply)];

/// The targeted creature deals damage equal to its current power to its controller.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(c) = cx.obj(0) else { return Some(()) };
    if game.obj(c).zone != Zone::Battlefield {
        return Some(());
    }
    let amount = game.power_toughness(c).0;
    let ctrl = game.obj(c).controller;
    deal_damage(game, c, Target::Player(ctrl), amount, false);
    Some(())
}
