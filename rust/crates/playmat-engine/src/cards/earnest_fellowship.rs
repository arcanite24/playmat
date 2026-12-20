//! Earnest Fellowship: "Each creature has protection from its colors."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::continuous(
    "EarnestFellowship.EarnestFellowshipEffect",
    is_creature,
    Layer::Ability(protection_from_own_colors),
)];

/// Matches every creature on the battlefield while Earnest Fellowship is on the battlefield.
fn is_creature(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield
        && game.obj(id).zone == Zone::Battlefield
        && game.has_type(id, CardType::Creature)
}

/// Grants protection from each of the creature's current colors (Layer 5 is already applied).
fn protection_from_own_colors(game: &Game, _cx: &StaticCx, id: ObjId) -> Vec<AbilityDef> {
    game.colors(id)
        .into_iter()
        .map(|c| AbilityDef::ProtectionFromColorAbility { c })
        .collect()
}
