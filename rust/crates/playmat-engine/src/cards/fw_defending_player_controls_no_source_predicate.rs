//! `DefendingPlayerControlsNoSourcePredicate`: true during the combat phase if the permanent
//! is controlled by an opponent of the active player.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("DefendingPlayerControlsNoSourcePredicate", pred)];

fn pred(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let in_combat = matches!(
        game.step,
        Some(
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    );
    if !in_combat {
        return false;
    }
    let Some(active) = game.active else {
        return false;
    };
    game.opponents_of(active).contains(&game.obj(id).controller)
}
