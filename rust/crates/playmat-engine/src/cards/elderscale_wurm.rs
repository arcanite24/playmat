//! Elderscale Wurm: "When Elderscale Wurm enters, if your life total is less than 7, your life total becomes 7."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("ElderscaleWurm.ElderscaleWurmSetLifeEffect", apply)];

/// Raises the controller's life total to 7 if it is currently less than 7.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let life = game.player(you).life;
    if life < 7 {
        gain_life(game, you, 7 - life);
    }
    Some(())
}
