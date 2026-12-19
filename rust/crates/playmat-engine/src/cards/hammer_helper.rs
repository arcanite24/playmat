//! Hammer Helper: "Gain control of target creature until end of turn. Untap that creature and roll a six-sided die.
//! Until end of turn, it gains haste and gets +X/+0, where X is the result."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("HammerHelper.HammerHelperEffect", apply)];

/// Takes control of the target creature until end of turn, untaps it, rolls a d6, and gives it +X/+0 and haste.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let controller = cx.controller();
    cx.run_on(
        game,
        d,
        &[EffectDef::GainControlTargetEffect { duration: "EndOfTurn".into() }],
        vec![Target::Obj(target)],
    );
    untap_permanent(game, target);
    let amount = roll_die(game, controller, 6, cx.source_id());
    boost(game, target, amount, 0, Duration::EndOfTurn);
    grant(game, target, &AbilityDef::HasteAbility);
    Some(())
}
