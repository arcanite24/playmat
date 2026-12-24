//! Raphael, Tag Team Tough: "Menace. Whenever Raphael deals combat damage to a player for the first time each turn,
//! untap all attacking creatures. After this combat phase, there is an additional combat phase."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RaphaelTagTeamTough.RaphaelTagTeamToughTriggeredAbility",
    "new DealsCombatDamageToAPlayerTriggeredAbility(new UntapAllEffect(StaticFilters.FILTER_ATTACKING_CREATURES), false)",
    first_time_each_turn,
)];

/// Matches the first time this permanent deals combat damage to a player each turn.
fn first_time_each_turn(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let src = item.card;
    let zcc = game.obj(src).zcc;
    game.watch
        .damage
        .iter()
        .filter(|d| d.combat && d.source == src && d.source_zcc == zcc && matches!(d.to, Target::Player(_)))
        .count()
        == 1
}
