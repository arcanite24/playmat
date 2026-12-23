//! Force Bubble: "If damage would be dealt to you, put that many depletion counters on Force Bubble instead. When
//! there are four or more depletion counters on Force Bubble, sacrifice it. At the beginning of each end step, remove
//! all depletion counters from Force Bubble."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::replacement(
        "ForceBubble.ForceBubbleReplacementEffect",
        &[EventType::DamagePlayer],
        applies_damage,
        replace_damage,
    ),
    Handler::trigger(
        "ForceBubble.ForceBubbleStateTriggeredAbility",
        "StateTriggeredAbility",
        four_or_more_depletion,
    ),
];

fn applies_damage(_: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePlayer && ev.player == cx.controller
}

fn replace_damage(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if ev.amount > 0 && game.obj(cx.source).zone == Zone::Battlefield {
        add_counters_by(game, cx.source, "depletion", ev.amount, Some(cx.controller));
    }
    true
}

/// CR 603.8 state trigger: fires while Force Bubble has four or more depletion counters, with no intervening-if check
/// on resolution.
fn four_or_more_depletion(game: &Game, t: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == t.card && r.ability == t.ability) {
        return true;
    }
    game.obj(t.card).zone == Zone::Battlefield && game.obj(t.card).counter("depletion") >= 4
}
