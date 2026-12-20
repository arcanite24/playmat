//! Quest for the Nihil Stone: "Whenever an opponent discards a card, you may put a quest counter on Quest for the
//! Nihil Stone. At the beginning of each opponent's upkeep, if that player has no cards in hand and Quest for the
//! Nihil Stone has two or more quest counters on it, you may have that player lose 5 life."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "QuestForTheNihilStone.QuestForTheNihilStoneTriggeredAbility",
    "new BeginningOfUpkeepTriggeredAbility(TargetController.OPPONENT, new LoseLifeTargetEffect(5), true)",
    no_cards_and_two_counters,
)];

/// Matches when the active opponent has no cards in hand and Quest for the Nihil Stone has at least two quest counters
/// (using LKI counters if it has left the battlefield). Checked on trigger and again on resolution.
fn no_cards_and_two_counters(game: &Game, t: &StackItem) -> bool {
    let Some(Target::Player(opponent)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    if opponent == t.controller || !game.player(opponent).hand.is_empty() {
        return false;
    }
    let o = game.obj(t.card);
    let on_bf = o.zone == Zone::Battlefield && t.ability.is_some_and(|(_, zcc)| zcc == o.zcc);
    let counters: i32 = if on_bf {
        o.counter("quest")
    } else {
        o.lki_counters.iter().filter(|(n, _)| n == "quest").map(|(_, k)| *k).sum()
    };
    counters >= 2
}
