//! Jokulmorder: "Whenever you play an Island, you may untap Jokulmorder."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Jokulmorder.JokulmorderTriggeredAbility",
    "new PlayLandOrCastSpellTriggeredAbility(new UntapSourceEffect(), false, true)",
    your_island_played,
)];

/// Filters `PlayLandOrCastSpellTriggeredAbility` down to `LAND_PLAYED` for an Island you control.
fn your_island_played(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell.is_none()
        && t.entering
            .is_some_and(|land| game.obj(land).controller == t.controller && game.has_subtype(land, "Island"))
}
