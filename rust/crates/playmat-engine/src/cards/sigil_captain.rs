//! Sigil Captain: "Whenever a creature you control enters, if that creature is 1/1, put two +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "SigilCaptain.SigilCaptainTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(Zone.BATTLEFIELD, new AddCountersTargetEffect(CounterType.P1P1.createInstance(2)), StaticFilters.FILTER_CONTROLLED_CREATURE, false, SetTargetPointer.PERMANENT)",
    is_one_one,
)];

/// `ENTERS_THE_BATTLEFIELD` for a creature you control whose power and toughness are both 1 (checked on trigger and
/// resolution as an intervening "if").
fn is_one_one(game: &Game, item: &StackItem) -> bool {
    item.entering
        .is_some_and(|e| game.obj(e).zone == Zone::Battlefield && game.power_toughness(e) == (1, 1))
}
