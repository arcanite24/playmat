//! Price of Glory: "Whenever a player taps a land for mana, if it's not that player's turn, destroy that land."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "PriceOfGlory.PriceOfGloryAbility",
    "new TapForManaAllTriggeredAbility(new DestroyTargetEffect(), StaticFilters.FILTER_LAND, SetTargetPointer.PERMANENT)",
    not_players_turn,
)];

/// `TAPPED_FOR_MANA` for a land whose controller is not the active player. Guarded on resolution because
/// `PriceOfGloryAbility` does not override `checkInterveningIfClause`.
fn not_players_turn(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    matches!(
        t.targets.first().and_then(|g| g.first()),
        Some(Target::Obj(id)) if game.active != Some(game.obj(*id).controller)
    )
}
