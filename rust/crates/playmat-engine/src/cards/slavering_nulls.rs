//! Slavering Nulls: "Whenever Slavering Nulls deals combat damage to a player, if you control a Swamp, you may have
//! that player discard a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SlaveringNulls.SlaveringNullsTriggeredAbility",
    "new DealsCombatDamageToAPlayerTriggeredAbility(new DiscardTargetEffect(1), true, true)",
    controls_swamp,
)];

/// Intervening "if you control a Swamp" (checked both when triggering and when resolving).
fn controls_swamp(game: &Game, t: &StackItem) -> bool {
    let you = t.controller;
    game.battlefield.iter().any(|&id| {
        let o = game.obj(id);
        !o.phased_out && o.controller == you && game.has_type(id, CardType::Land) && game.has_subtype(id, "Swamp")
    })
}
