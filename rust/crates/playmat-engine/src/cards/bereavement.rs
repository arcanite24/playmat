//! Bereavement: "Whenever a green creature dies, its controller discards a card."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Bereavement.BereavementTriggeredAbility",
    "new DiesCreatureTriggeredAbility(Zone.BATTLEFIELD, new DiscardTargetEffect(1), false, StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PLAYER)",
    is_green,
)];

/// `ZONE_CHANGE` dies event of a green creature, using its last known information if present; returns true on
/// resolution so there is no intervening-if recheck.
fn is_green(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((died, _)) = item.died else { return false };
    let o = game.obj(died);
    let colors = o.lki_def.as_ref().map_or_else(|| game.colors(died), |d| d.colors.clone());
    colors.contains(&Color::G)
}
