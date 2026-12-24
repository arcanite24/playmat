//! Dwarven Sea Clan: "{T}: Choose target attacking or blocking creature whose controller controls an Island.
//! Dwarven Sea Clan deals 2 damage to that creature at end of combat. Activate only before the end of combat step."

use super::*;
use crate::state::Step;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("DwarvenSeaClan.BeforeEndCombatCondition", check),
    Handler::predicate("DwarvenSeaClan.ControllerControlsIslandPredicate", controller_controls_island),
];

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

fn controller_controls_island(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let object = game.obj(id);
    (object.attacking.is_some() || !object.blocking.is_empty())
        && game.battlefield.iter().any(|land| {
            game.obj(*land).controller == object.controller
                && game.has_type(*land, CardType::Land)
                && game.has_subtype(*land, "Island")
        })
}
