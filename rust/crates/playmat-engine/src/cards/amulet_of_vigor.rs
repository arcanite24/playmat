//! Amulet of Vigor: "Whenever a permanent enters the battlefield tapped and under your control, untap it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AmuletOfVigor.AmuletOfVigorTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new UntapTargetEffect(), StaticFilters.FILTER_CONTROLLED_PERMANENT, false, SetTargetPointer.PERMANENT)",
    entered_tapped,
)];

/// `checkTrigger`: the permanent that entered under your control entered tapped. Not an intervening "if", so return
/// true once resolving so untapping it in response does not cancel the trigger.
fn entered_tapped(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.entering.is_some_and(|o| {
        let obj = game.obj(o);
        obj.zone == Zone::Battlefield && obj.tapped
    })
}
