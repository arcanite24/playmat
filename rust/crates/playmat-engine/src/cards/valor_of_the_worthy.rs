//! Valor of the Worthy: "When enchanted creature leaves the battlefield, create a 1/1 white Spirit creature token
//! with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ValorOfTheWorthy.LeavesTheBattlefieldAttachedTriggeredAbility",
    "new LeavesBattlefieldAllTriggeredAbility(new CreateTokenEffect(new SpiritWhiteToken()), StaticFilters.FILTER_PERMANENT)",
    enchanted_left,
)];

/// Matches Java's `LeavesTheBattlefieldAttachedTriggeredAbility.checkTrigger`: the permanent that left the
/// battlefield was the one this Aura was attached to (using LKI if the Aura also left).
fn enchanted_left(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(left) = item.left else { return false };
    let o = game.obj(item.card);
    let attached = if o.zone == Zone::Battlefield { o.attached_to } else { o.lki_attached_to };
    attached.is_some_and(|(to, _)| to == left)
}
