//! War Barge: "{3}: Target creature gains islandwalk until end of turn. When War Barge leaves the battlefield this
//! turn, destroy that creature. A creature destroyed this way can't be regenerated."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "WarBarge.WarBargeDelayedTriggeredAbility",
    "new LeavesBattlefieldAllTriggeredAbility(new DestroyTargetEffect(true), StaticFilters.FILTER_PERMANENT)",
    source_left,
)];

/// Delayed `ZONE_CHANGE` trigger: matches when the permanent that left the battlefield is the exact War Barge object
/// that created this delayed trigger. No intervening "if", so allow resolution once stacked.
fn source_left(game: &Game, item: &StackItem) -> bool {
    let Some(h) = item.from_delayed else { return false };
    if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(h)) {
        return true;
    }
    let Some(left) = item.left else { return false };
    let Some(dt) = game.delayed_triggers.iter().find(|dt| dt.holder == h) else { return false };
    left == dt.source.0 && game.obj(left).zcc == dt.source.1 + 1
}
