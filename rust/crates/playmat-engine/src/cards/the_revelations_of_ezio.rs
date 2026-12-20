//! The Revelations of Ezio: "I -- Destroy target tapped creature an opponent controls.
//! II -- Whenever an Assassin you control attacks this turn, put a +1/+1 counter on it.
//! III -- Return target Assassin creature card from your graveyard to the battlefield with an additional +1/+1 counter
//! on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheRevelationsOfEzio.TheRevelationsOfEzioTriggeredAbility",
    "new AttacksAllTriggeredAbility(new AddCountersTargetEffect(CounterType.P1P1.createInstance()), false, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PERMANENT, false)",
    is_assassin_you_control,
)];

/// Matches when the attacking creature is an Assassin controlled by the delayed trigger's controller.
/// Guarded on resolution because delayed triggers have no intervening-if check.
fn is_assassin_you_control(game: &Game, item: &StackItem) -> bool {
    if let Some(holder) = item.from_delayed {
        if game.resolving_item.as_ref().is_some_and(|r| r.from_delayed == Some(holder)) {
            return true;
        }
    }
    let Some(Target::Obj(attacker)) = item.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    game.obj(attacker).controller == item.controller && game.has_subtype(attacker, "Assassin")
}
