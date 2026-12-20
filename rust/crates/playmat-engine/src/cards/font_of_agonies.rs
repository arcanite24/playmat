//! Font of Agonies: "Whenever you pay life, put that many blood counters on Font of Agonies.
//! {1}{B}, Remove four blood counters from Font of Agonies: Destroy target creature."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "FontOfAgonies.FontOfAgoniesTriggeredAbility",
        "new LifePaidTriggeredAbility(new FontOfAgoniesEffect())",
        life_paid_positive,
    ),
    Handler::effect("FontOfAgonies.FontOfAgoniesEffect", add_blood_counters),
];

/// Checks `event.getAmount() > 0` when the trigger fires (Java's `checkTrigger`; no intervening-if on resolve).
fn life_paid_positive(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    item.x > 0
}

/// Puts `item.x` blood counters on Font of Agonies if it is still the same permanent on the battlefield.
fn add_blood_counters(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if cx.source_on_battlefield(game) && cx.item.x > 0 {
        add_counters_by(game, cx.source_id(), "blood", cx.item.x, Some(cx.controller()));
    }
    Some(())
}
