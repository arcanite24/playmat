//! Forbidden Orchard: "{T}: Add one mana of any color. Whenever you tap Forbidden Orchard for mana, create a 1/1
//! colorless Spirit creature token under target opponent's control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ForbiddenOrchard.ForbiddenOrchardTriggeredAbility",
    "new TapForManaAllTriggeredAbility(new CreateTokenTargetEffect(new SpiritToken()), StaticFilters.FILTER_LAND, SetTargetPointer.PERMANENT)",
    tapped_self,
)];

/// Checks that the land tapped for mana is this permanent itself (and controlled by the trigger's controller);
/// returns true on resolution after `TargetOpponent` has replaced the target pointer.
fn tapped_self(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    matches!(t.targets.first().and_then(|g| g.first()), Some(Target::Obj(id)) if *id == t.card && game.obj(*id).controller == t.controller)
}
