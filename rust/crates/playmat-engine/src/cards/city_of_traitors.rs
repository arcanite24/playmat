//! City of Traitors: "When you play another land, sacrifice City of Traitors. {T}: Add {C}{C}."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "CityOfTraitors.CityOfTraitorsTriggeredAbility",
    "new PlayLandOrCastSpellTriggeredAbility(new SacrificeSourceEffect())",
    another_land_played,
)];

/// Filters `PlayLandOrCastSpellTriggeredAbility` down to `LAND_PLAYED` for a land other than this one.
fn another_land_played(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell.is_none()
        && t.entering.is_some_and(|land| land != t.card && game.has_type(land, CardType::Land))
}
