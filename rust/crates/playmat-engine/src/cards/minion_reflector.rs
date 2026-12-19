//! Minion Reflector: "Whenever a nontoken creature you control enters, you may pay {2}. If you do, create a token
//! that's a copy of that creature, except it has haste and 'At the beginning of the end step, sacrifice this
//! permanent.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MinionReflector.MinionReflectorEffect", apply).effects(&[
    r#"new GainAbilityTargetEffect(new BeginningOfEndStepTriggeredAbility(TargetController.ANY, new SacrificeSourceEffect(), false), Duration.Custom)"#,
])];

/// Creates a token copy of the creature that entered with haste and grants it "At the beginning of the end step,
/// sacrifice this permanent."
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(it) = cx.item.entering.or_else(|| cx.obj(0)) else {
        return Some(());
    };
    let made = token_copy_with(game, d, it, you, None, true);
    if d.stopped() {
        return None;
    }
    for t in made {
        if game.obj(t).zone == Zone::Battlefield {
            cx.run_on(game, d, cx.effects, vec![Target::Obj(t)]);
            if d.stopped() {
                return None;
            }
        }
    }
    Some(())
}
