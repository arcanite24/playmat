//! Basandra, Battle Seraph: "Flying. Players can't cast spells during combat. {R}: Target creature attacks this turn if able."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::rule("BasandraBattleSeraph.BasandraBattleSeraphEffect", Rule::CantCast(cast_in_combat))];

/// `game.getTurnPhaseType() == TurnPhase.COMBAT`: from the beginning of combat to its end step
fn in_combat(game: &Game) -> bool {
    matches!(
        game.step,
        Some(
            Step::BeginCombat
                | Step::DeclareAttackers
                | Step::DeclareBlockers
                | Step::FirstCombatDamage
                | Step::CombatDamage
                | Step::EndCombat
        )
    )
}

/// `CAST_SPELL` during combat: any spell, by any player
fn cast_in_combat(game: &Game, _cx: &StaticCx, _seat: Seat, _id: ObjId, _face: &CardDef) -> bool {
    in_combat(game)
}
