//! Desert Were-Worm: "This creature gets +2/+0 for each Mountain you control. Whenever you attack with creatures with
//! total power 12 or greater for the first time each turn, untap all attacking creatures. After this phase, there is
//! an additional combat phase."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "DesertWereWorm.DesertWereWormAttackAbility",
    "new AttacksWithCreaturesTriggeredAbility($0, 1).setTriggersLimitEachTurn(1)",
    total_power_at_least_12,
)];

/// Checks that the player's currently attacking creatures have total power 12 or greater when triggered.
/// On resolution, returns true because the ability has no intervening-if clause. The per-turn limit of 1 on the
/// base trigger ensures it fires only on the first qualifying attack each turn.
fn total_power_at_least_12(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let total_power: i32 = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            let o = game.obj(id);
            o.controller == item.controller && o.attacking.is_some() && game.has_type(id, CardType::Creature)
        })
        .map(|id| game.power_toughness(id).0)
        .sum();
    total_power >= 12
}
