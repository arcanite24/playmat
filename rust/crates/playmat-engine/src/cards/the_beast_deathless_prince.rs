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
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some((damager, _)) = item.combat_damager else {
        return false;
    };
    // `DealsDamageToAPlayerAllTriggeredAbility` with `affectController=false` populates `item.targets` with the
    // damager's controller rather than the damaged player; read the actual damaged player from `game.watch.damage`.
    let Some(damaged) = game.watch.damage.iter().rev().find_map(|d| {
        if d.source == damager && d.combat {
            match d.to {
                Target::Player(p) => Some(p),
                Target::Obj(_) => None,
            }
        } else {
            None
        }
    }) else {
        return false;
    };
    game.obj(damager).owner == damaged
}
