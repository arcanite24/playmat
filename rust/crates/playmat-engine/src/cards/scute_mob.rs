//! Scute Mob: "At the beginning of your upkeep, if you control five or more lands, put four +1/+1 counters on Scute
//! Mob."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "ScuteMob.ScuteMobAbility",
    "new BeginningOfUpkeepTriggeredAbility(TargetController.YOU, new AddCountersSourceEffect(CounterType.P1P1.createInstance(4)), false)",
    five_or_more_lands,
)];

/// Intervening "if you control five or more lands" (checked on trigger and on resolution).
fn five_or_more_lands(game: &Game, t: &StackItem) -> bool {
    let you = t.controller;
    game.battlefield
        .iter()
        .filter(|&&id| {
            let o = game.obj(id);
            !o.phased_out && o.controller == you && game.has_type(id, CardType::Land)
        })
        .count()
        >= 5
}
