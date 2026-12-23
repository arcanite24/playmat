//! Dwarven Sea Clan: "{T}: Choose target attacking or blocking creature whose controller controls an Island.
//! Dwarven Sea Clan deals 2 damage to that creature at end of combat. Activate only before the end of combat step."

use super::*;
use crate::state::Step;

pub const HANDLERS: &[Handler] = &[Handler::condition("DwarvenSeaClan.BeforeEndCombatCondition", check)];

fn check(game: &Game, _you: Seat, _source: ObjId) -> bool {
    matches!(
        game.step,
        Some(
            Step::Untap
                | Step::Upkeep
                | Step::Draw
                | Step::PrecombatMain
                | Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
        )
    )
}
