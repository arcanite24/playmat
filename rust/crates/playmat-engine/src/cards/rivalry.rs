//! Rivalry: "At the beginning of each player's upkeep, if that player controls more lands than each other player,
//! Rivalry deals 2 damage to them."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Rivalry.RivalryTriggeredAbility",
    "new BeginningOfUpkeepTriggeredAbility(TargetController.ANY, new DamageTargetEffect(2), false)",
    controls_most_lands,
)];

/// Intervening "if": checked both when triggering and when resolving against the active player's land count compared
/// to each other active player still in the game.
fn controls_most_lands(game: &Game, _item: &StackItem) -> bool {
    let Some(active) = game.active else { return false };
    let land_count = |p: Seat| {
        game.battlefield
            .iter()
            .filter(|o| {
                let obj = game.obj(**o);
                obj.controller == p && !obj.phased_out && game.has_type(**o, CardType::Land)
            })
            .count()
    };
    let active_lands = land_count(active);
    (0..game.seats()).filter(|&p| p != active && !game.player(p).lost).all(|p| active_lands > land_count(p))
}
