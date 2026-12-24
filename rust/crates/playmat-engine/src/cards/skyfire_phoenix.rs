//! Skyfire Phoenix: "Flying, haste. When you cast your commander, return Skyfire Phoenix from your graveyard to the
//! battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SkyfirePhoenix.SkyfirePhoenixTriggeredAbility",
    "new SpellCastControllerTriggeredAbility(Zone.GRAVEYARD, new ReturnSourceFromGraveyardToBattlefieldEffect(false, false), StaticFilters.FILTER_SPELL, false, SetTargetPointer.NONE)",
    is_commander,
)];

fn is_commander(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    t.cast_spell.is_some_and(|s| game.obj(s).is_commander)
}
