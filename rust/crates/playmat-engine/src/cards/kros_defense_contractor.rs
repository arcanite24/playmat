//! Kros, Defense Contractor: "Whenever you put one or more counters on a creature you don't control, tap that
//! creature and goad it. It gains trample until your next turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("KrosDefenseContractor.KrosDefenseContractorEffect", apply)];

/// Taps the creature, goads it until the controller's next turn, and grants it trample until the controller's next
/// turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(creature) = cx.obj(0) else {
        return Some(());
    };
    if game.obj(creature).zone != Zone::Battlefield {
        return Some(());
    }
    tap(game, creature);
    let zcc = game.obj(creature).zcc;
    game.goaded.push((creature, zcc, you));
    Arc::make_mut(&mut game.grants).push(crate::state::Grant {
        target: creature,
        zcc,
        ability: AbilityDef::TrampleAbility,
        until_end_of_turn: false,
        until_turn_of: Some(you),
    });
    Some(())
}
