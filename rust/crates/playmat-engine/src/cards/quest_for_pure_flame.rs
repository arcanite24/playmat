//! Quest for Pure Flame: "Whenever a source you control deals damage to an opponent, you may put a quest counter on
//! Quest for Pure Flame. Remove four quest counters from Quest for Pure Flame and sacrifice it: If any source you
//! control would deal damage to a permanent or player this turn, it deals double that damage to that permanent or
//! player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "QuestForPureFlame.QuestForPureFlameTriggeredAbility",
        "new DamagedPlayerTriggeredAbility(new AddCountersSourceEffect(CounterType.QUEST.createInstance()), true)",
        your_source_damaged_opponent,
    ),
    Handler::replacement(
        "QuestForPureFlame.QuestForPureFlameEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    ),
];

/// Matches when a source controlled by this trigger's controller dealt damage to an opponent.
fn your_source_damaged_opponent(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(src) = item.entering else { return false };
    if game.obj(src).controller != item.controller {
        return false;
    }
    game.watch.damage.last().is_some_and(|d| {
        d.source == src
            && d.source_controller == item.controller
            && matches!(d.to, Target::Player(p) if p != item.controller)
    })
}

fn source_controller(game: &Game, id: ObjId) -> Seat {
    game.stack.iter().find(|i| i.card == id && i.ability.is_none()).map_or(game.obj(id).controller, |i| i.controller)
}

/// Matches damage events whose source is controlled by this effect's controller.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    matches!(ev.kind, EventType::DamagePlayer | EventType::DamagePermanent)
        && ev.amount > 0
        && ev.source.is_some_and(|s| source_controller(game, s) == cx.controller)
}

/// Doubles the damage amount.
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
