//! The Beast, Deathless Prince: "When you cast this spell, gain control of target creature until end of turn. Untap it.
//! It gains menace and haste until end of turn. The Beast enters tapped with six stun counters on it. Whenever a
//! creature deals combat damage to its owner, untap The Beast and draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "TheBeastDeathlessPrince.TheBeastDeathlessPrinceTriggeredAbility",
    "new DealsDamageToAPlayerAllTriggeredAbility(new UntapSourceEffect(), StaticFilters.FILTER_PERMANENT_CREATURE, false, SetTargetPointer.PLAYER, true, false)",
    dealt_combat_to_owner,
)];

fn dealt_combat_to_owner(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    let Some((damager, _)) = item.combat_damager else {
        return false;
    };
    let Some(Target::Player(damaged)) = item.targets.first().and_then(|ts| ts.first()).copied() else {
        return false;
    };
    game.obj(damager).owner == damaged
}
