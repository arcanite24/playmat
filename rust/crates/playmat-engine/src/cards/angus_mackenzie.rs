//! Angus Mackenzie can be activated before the combat damage step.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("BeforeCombatDamageCondition", before_damage)];

fn before_damage(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.step.map_or(true, |step| step < crate::state::Step::FirstCombatDamage)
}
