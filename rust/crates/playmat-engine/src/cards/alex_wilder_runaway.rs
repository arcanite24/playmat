//! Alex Wilder, Runaway: "Whenever Alex Wilder or another creature you control enters, if you cast it from anywhere
//! other than your hand, it gets +2/+0 and gains haste until end of turn." (`AlexWilderRunawayTriggeredAbility`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "AlexWilderRunaway.AlexWilderRunawayTriggeredAbility",
    "new EntersBattlefieldThisOrAnotherTriggeredAbility(new BoostTargetEffect(2, 0).setText(\"it gets +2/+0\"), StaticFilters.FILTER_PERMANENT_CREATURE_CONTROLLED, false, SetTargetPointer.PERMANENT, true)",
    cast_from_not_hand,
)];

fn cast_from_not_hand(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(entering) = item.entering else { return false };
    let o = game.obj(entering);
    o.entered_from == Some(Zone::Stack) && o.cast_from.is_some_and(|z| z != Zone::Hand)
}
