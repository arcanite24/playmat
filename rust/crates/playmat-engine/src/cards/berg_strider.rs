//! Berg Strider: "When Berg Strider enters, tap target artifact or creature an opponent controls. If {S} was spent to
//! cast this spell, that permanent doesn't untap during its controller's next untap step."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BergStrider.BergStriderEffect", apply)
    .effects(&["new DontUntapInControllersNextUntapStepTargetEffect()"])];

/// `ManaPaidSourceWatcher.getSnowPaid`: if snow mana was spent to cast this spell, the target permanent does not untap
/// during its controller's next untap step.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if game.obj(cx.source_id()).snow_spent > 0 {
        cx.run(game, d, cx.effects);
    }
    (!d.stopped()).then_some(())
}
