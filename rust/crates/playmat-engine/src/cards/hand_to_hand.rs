//! Hand to Hand: "During combat, players can't cast instant spells or activate abilities that aren't mana abilities."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "HandToHand.HandToHandEffect",
    Rule::Several(&[Rule::CantCast(instant_in_combat), Rule::CantActivate(activate_in_combat)]),
)];

/// `game.getTurnPhaseType() == TurnPhase.COMBAT`: from beginning of combat through end of combat.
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

/// `CAST_SPELL` during combat of an instant spell by any player.
fn instant_in_combat(game: &Game, cx: &StaticCx, _seat: Seat, _id: ObjId, face: &CardDef) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && in_combat(game) && face.types.contains(&CardType::Instant)
}

/// `ACTIVATE_ABILITY` during combat of a non-mana activated ability (the hook is only queried for those).
fn activate_in_combat(game: &Game, cx: &StaticCx, _seat: Seat, _id: ObjId, _index: usize) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && in_combat(game)
}
