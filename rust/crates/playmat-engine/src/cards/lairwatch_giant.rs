//! Lairwatch Giant: "Lairwatch Giant can block an additional creature each combat. Whenever Lairwatch Giant blocks
//! two or more creatures, it gains first strike until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LairwatchGiant.LairwatchGiantTriggeredAbility",
    "new BlocksSourceTriggeredAbility(new GainAbilitySourceEffect(FirstStrikeAbility.getInstance(), Duration.EndOfTurn))",
    blocks_two_or_more,
)];

/// `DECLARED_BLOCKERS` where this creature was declared to block two or more creatures (`permanent.getBlocking() > 1`).
/// No intervening-if clause, so returns `true` on resolution.
fn blocks_two_or_more(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.obj(t.card).blocks >= 2
}
