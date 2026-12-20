//! Brinelin, the Moon Kraken: "When Brinelin, the Moon Kraken enters or whenever you cast a spell with mana value 6 or
//! greater, you may return target nonland permanent to its owner's hand. Partner"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BrinelinTheMoonKraken.BrinelinTheMoonKrakenTriggeredAbility",
    "new OrTriggeredAbility(Zone.BATTLEFIELD, new ReturnToHandTargetEffect(), true, null, new EntersBattlefieldTriggeredAbility(null), new SpellCastControllerTriggeredAbility(null, StaticFilters.FILTER_SPELL_A, false))",
    enters_or_big_spell,
)];

/// `ENTERS_THE_BATTLEFIELD` for this permanent, or `SPELL_CAST` by you with mana value 6 or greater.
/// `OrTriggeredAbility` sets `cast_spell` only on the spell-cast branch, and `x` holds its mana value (X included).
fn enters_or_big_spell(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.cast_spell.is_none() || item.x >= 6
}
