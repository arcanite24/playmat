//! Lost Auramancers: "When Lost Auramancers dies, if it had no time counters on it, you may search your library
//! for an enchantment card, put it onto the battlefield, then shuffle."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LostAuramancers.LostAuramancersAbility",
    "new DiesSourceTriggeredAbility(new SearchLibraryPutInPlayEffect(new TargetCardInLibrary(new FilterEnchantmentCard())), true)",
    no_time_counters,
)];

fn no_time_counters(game: &Game, t: &StackItem) -> bool {
    game.watch
        .left_battlefield
        .iter()
        .rev()
        .find(|l| l.id == t.card && l.died)
        .is_none_or(|l| !l.counters.iter().any(|(name, n)| name == "time" && *n > 0))
}
