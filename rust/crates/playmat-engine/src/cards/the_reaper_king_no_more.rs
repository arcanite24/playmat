//! The Reaper, King No More: "When The Reaper enters, put a -1/-1 counter on each of up to two target creatures.
//! Whenever a creature an opponent controls with a -1/-1 counter on it dies, you may put that card onto the
//! battlefield under your control. Do this only once each turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheReaperKingNoMore.TheReaperKingNoMoreTriggeredAbility",
    "new DiesCreatureTriggeredAbility(new ReturnToBattlefieldUnderYourControlTargetEffect(), true, StaticFilters.FILTER_OPPONENTS_PERMANENT_CREATURE, true).setDoOnlyOnceEachTurn(true)",
    has_m1m1_counter,
)];

/// `ZONE_CHANGE` dies event of a creature an opponent controls that had a -1/-1 counter on it (from LKI counters);
/// returns true on resolution so there is no intervening-if recheck.
fn has_m1m1_counter(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((died, _)) = item.died else { return false };
    game.obj(died).lki_counters.iter().any(|(k, n)| k == "-1/-1" && *n > 0)
}
