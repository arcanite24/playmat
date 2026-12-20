//! Loot Dispute: "When Loot Dispute enters the battlefield, you take the initiative and create a Treasure token.
//! Whenever you attack a player who has the initiative, create a Treasure token. Loud Ruckus - Whenever you complete a
//! dungeon, create a 5/5 red Dragon creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "LootDispute.LootDisputeTriggeredAbility",
    "new AttacksPlayerWithCreaturesTriggeredAbility(new CreateTokenEffect(new TreasureToken()), 1, StaticFilters.FILTER_CONTROLLED_CREATURE, SetTargetPointer.PLAYER, true)",
    defending_has_initiative,
)];

/// `DEFENDER_ATTACKED` where you are attacking a player who currently has the initiative; returns true on resolution
/// so there is no intervening-if recheck.
fn defending_has_initiative(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    game.active == Some(item.controller)
        && matches!(
            item.targets.first().and_then(|ts| ts.first()),
            Some(Target::Player(p)) if game.initiative == Some(*p)
        )
}
