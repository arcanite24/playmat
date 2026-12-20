//! Dredging Claw: "Equipped creature gets +1/+0 and has menace. Whenever a creature enters from your graveyard, you
//! may attach Dredging Claw to it. Equip {1}{B}"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DredgingClaw.DredgingClawTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new AttachEffect(Outcome.BoostCreature), StaticFilters.FILTER_PERMANENT_CREATURE, true, SetTargetPointer.PERMANENT)",
    entered_from_your_graveyard,
)];

/// Matches when the entering creature came from the controller's graveyard (`etbEvent.getFromZone() == Zone.GRAVEYARD`
/// and `isControlledBy(etbEvent.getTarget().getOwnerId())`).
fn entered_from_your_graveyard(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(e) = item.entering else { return false };
    let o = game.obj(e);
    o.entered_from == Some(Zone::Graveyard) && o.owner == item.controller
}
