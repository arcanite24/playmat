//! Flourishing Defenses: "Whenever a -1/-1 counter is put on a creature, you may create a 1/1 green Elf Warrior
//! creature token."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "FlourishingDefenses.FlourishingDefensesTriggeredAbility",
    "new CounterAddedAllTriggeredAbility(new CreateTokenEffect(new ElfWarriorToken()), CounterType.M1M1, StaticFilters.FILTER_PERMANENT_CREATURE, TargetController.ANY, true)",
    any_batch,
)];
