//! Curator of Sun's Creation: "Whenever you discover, discover again for the same value. This ability triggers only
//! once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "CuratorOfSunsCreation.CuratorOfSunsCreationTriggeredAbility",
        "new DiscoveredTriggeredAbility(new CuratorOfSunsCreationDiscoverEffect()).setTriggersLimitEachTurn(1)",
        any_batch,
    ),
    Handler::effect("CuratorOfSunsCreation.CuratorOfSunsCreationDiscoverEffect", discover_again),
];

/// Discovers again for the amount recorded on the triggering `DISCOVERED` event (`StackItem::x`).
fn discover_again(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !discover(game, d, cx.controller(), cx.item.x) {
        return None;
    }
    Some(())
}
