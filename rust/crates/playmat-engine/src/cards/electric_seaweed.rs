//! Electric Seaweed: "Defender. Haste. When this creature enters, until end of turn, whenever another creature dies,
//! this creature deals 1 damage to each non-Wall creature. {T}: This creature deals 1 damage to any target."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ElectricSeaweed.ElectricSeaweedDelayedTriggeredAbility",
    "new DiesCreatureTriggeredAbility(new DamageAllEffect(1, filter), false, true)",
    another_creature,
)];

/// `ZONE_CHANGE` (dies): the dying creature is not this source permanent. Checked as it triggers only.
fn another_creature(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.from_delayed == item.from_delayed && r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    item.died.is_some_and(|(died, _)| died != item.card)
}
