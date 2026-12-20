//! Bossk: "Deathtouch. Whenever a land you control enters, if you control five or more lands, put a bounty counter on
//! target creature an opponent controls. Bounty: Whenever a creature an opponent controls with a bounty counter on it
//! dies, you may search your library for a basic land card, reveal it, put it into your hand, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "Bossk.BosskTriggeredAbility",
    "new EntersBattlefieldAllTriggeredAbility(new AddCountersTargetEffect(CounterType.BOUNTY.createInstance()), StaticFilters.FILTER_CONTROLLED_PERMANENT_LAND)",
    five_or_more_lands,
)];

/// Intervening "if you control five or more lands" (checked both on trigger and on resolution).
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
