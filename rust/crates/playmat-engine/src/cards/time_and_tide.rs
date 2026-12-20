//! Time and Tide: "Simultaneously, all phased-out creatures phase in and all creatures with phasing phase out."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TimeAndTide.TimeAndTideEffect", apply)];

/// Snapshots all phased-out creatures and all battlefield creatures with phasing, then phases out the latter and
/// phases in the former.
fn apply(game: &mut Game, _d: &mut dyn Decider, _cx: &EffectCx) -> Option<()> {
    let to_phase_in: Vec<ObjId> = game
        .phased
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature))
        .collect();
    let to_phase_out: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&o| game.has_type(o, CardType::Creature) && game.has_ability(o, &AbilityDef::PhasingAbility))
        .collect();
    for id in to_phase_out {
        phase_out(game, id);
    }
    for id in to_phase_in {
        game.phase_in(id);
    }
    Some(())
}
