//! Breathless Knight: "Flying, lifelink. Whenever Breathless Knight or another creature you control enters, if that
//! creature entered from a graveyard or you cast it from a graveyard, put a +1/+1 counter on Breathless Knight."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "BreathlessKnight.BreathlessKnightTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance()), StaticFilters.FILTER_CONTROLLED_CREATURE)",
    entered_or_cast_from_graveyard,
)];

/// `checkTrigger` only (no intervening-if recheck on resolution): the entering creature came from a graveyard or was
/// cast from a graveyard.
fn entered_or_cast_from_graveyard(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    let Some(e) = t.entering else { return false };
    let o = game.obj(e);
    o.entered_from == Some(Zone::Graveyard) || (o.cast && o.cast_from == Some(Zone::Graveyard))
}
