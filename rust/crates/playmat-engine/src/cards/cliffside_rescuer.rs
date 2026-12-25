//! Cliffside Rescuer: "Vigilance. {T}, Sacrifice Cliffside Rescuer: Target permanent you control gains protection
//! from each of your opponents until end of turn."

use super::*;
use crate::card::{Duration, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("CliffsideRescuer.CliffsideRescuerEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(target) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let filter = Filter(vec![Pred::Controller { who: "opponent".into() }]);
    let e = EffectDef::GainAbilityTargetEffect {
        ability: Box::new(AbilityDef::ProtectionAbility { filter, permanent_only: false }),
        duration: Duration::EndOfTurn,
    };
    cx.run_on(game, d, &[e], vec![Target::Obj(target)]);
    Some(())
}
