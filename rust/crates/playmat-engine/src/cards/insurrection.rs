//! Insurrection: "Untap all creatures and gain control of them until end of turn. They gain haste until end of
//! turn."

use super::*;
use crate::card::Duration;

pub const HANDLERS: &[Handler] = &[Handler::effect("Insurrection.InsurrectionEffect", apply)];

/// Untaps every active creature on the battlefield, gains control of it until end of turn, and gives it haste until
/// end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let creatures: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| !game.obj(id).phased_out && game.has_type(id, CardType::Creature))
        .collect();
    let gain_control = EffectDef::GainControlTargetEffect { duration: "EndOfTurn".into() };
    let gain_haste =
        EffectDef::GainAbilityTargetEffect { ability: Box::new(AbilityDef::HasteAbility), duration: Duration::EndOfTurn };
    for c in creatures {
        if game.obj(c).zone != Zone::Battlefield {
            continue;
        }
        untap_permanent(game, c);
        cx.run_on(game, d, &[gain_control.clone(), gain_haste.clone()], vec![Target::Obj(c)]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
