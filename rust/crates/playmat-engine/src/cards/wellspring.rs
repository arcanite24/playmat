//! Wellspring: "Enchant land. When Wellspring enters, gain control of enchanted land until end of turn. At the
//! beginning of your upkeep, untap enchanted land. You gain control of that land until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Wellspring.WellspringEffect", apply)];

/// Grants control of the enchanted land to Wellspring's controller until end of turn.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(land) = game.attached(cx.source_id()) else { return Some(()) };
    let effect = EffectDef::GainControlTargetEffect { duration: "EndOfTurn".into() };
    cx.run_on(game, d, &[effect], vec![Target::Obj(land)]);
    Some(())
}
