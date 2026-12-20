//! Oona's Blackguard: "Flying. Each other Rogue creature you control enters the battlefield with an additional +1/+1
//! counter on it. Whenever a creature you control with a +1/+1 counter on it deals combat damage to a player, that
//! player discards a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "OonasBlackguard.OonasBlackguardTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new DiscardTargetEffect(1), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.PLAYER, true, true)",
    has_p1p1_counter,
)];

/// `checkTrigger`: the creature you control that dealt combat damage has a +1/+1 counter (falling back to
/// `lki_counters` if it left the battlefield simultaneously). Returns true on resolution because this is not an
/// intervening "if".
fn has_p1p1_counter(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.combat_damager.is_some_and(|(o, zcc)| {
        let obj = game.obj(o);
        if obj.zone == Zone::Battlefield && obj.zcc == zcc {
            obj.counter("+1/+1") > 0
        } else {
            obj.lki_counters.iter().any(|(n, c)| n == "+1/+1" && *c > 0)
        }
    })
}
