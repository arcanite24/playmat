//! Mass Mutiny: "For each opponent, gain control of up to one target creature that player controls until end of
//! turn. Untap those creatures. They gain haste until end of turn."

use super::*;
use crate::card::Duration;

pub const HANDLERS: &[Handler] = &[Handler::effect("MassMutiny.MassMutinyEffect", apply)];

/// For each targeted creature across all target groups, gains control of it until end of turn, grants it haste
/// until end of turn, and untaps it.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let gain_control = EffectDef::GainControlTargetEffect { duration: "EndOfTurn".into() };
    let gain_haste =
        EffectDef::GainAbilityTargetEffect { ability: Box::new(AbilityDef::HasteAbility), duration: Duration::EndOfTurn };
    for group in cx.legal {
        for t in group {
            if let Target::Obj(c) = *t {
                if game.obj(c).zone != Zone::Battlefield {
                    continue;
                }
                cx.run_on(game, d, &[gain_control.clone(), gain_haste.clone()], vec![Target::Obj(c)]);
                if d.stopped() {
                    return None;
                }
                untap_permanent(game, c);
            }
        }
    }
    Some(())
}
