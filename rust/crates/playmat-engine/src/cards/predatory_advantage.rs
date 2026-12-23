//! Predatory Advantage: "At the beginning of each opponent's end step, if that player didn't cast a creature spell
//! this turn, create a 2/2 green Lizard creature token." (`DidNotCastCreatureCondition`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "PredatoryAdvantage.DidNotCastCreatureCondition",
    did_not_cast_creature,
)];

fn did_not_cast_creature(game: &Game, you: Seat, _source: ObjId) -> bool {
    let Some(active) = game.active else { return false };
    active != you && !game.watch.spells.iter().any(|s| s.caster == active && s.creature)
}
