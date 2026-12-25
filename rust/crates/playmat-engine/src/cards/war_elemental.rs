//! War Elemental: "When War Elemental enters the battlefield, sacrifice it unless an opponent was dealt damage this
//! turn. Whenever an opponent is dealt damage, put that many +1/+1 counters on War Elemental."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("WarElemental.WarElementalCondition", opp_dealt_damage),
    Handler::trigger(
        "WarElemental.WarElementalTriggeredAbility",
        "new DamagedPlayerTriggeredAbility(new AddCountersSourceEffect(CounterType.P1P1.createInstance(), SavedDamageValue.MANY))",
        opponent_dealt_damage,
    ),
];

fn opp_dealt_damage(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.damaged_players.iter().any(|&(_, _, seat)| seat != you)
}

fn opponent_dealt_damage(game: &Game, item: &StackItem) -> bool {
    if game
        .resolving_item
        .as_ref()
        .is_some_and(|r| r.card == item.card && r.ability == item.ability)
    {
        return true;
    }
    matches!(game.watch.damage.last().map(|d| d.to), Some(Target::Player(p)) if p != item.controller)
}
