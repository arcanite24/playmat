//! Zabaz, the Glimmerwasp: "Modular 1. If a modular triggered ability would put one or more +1/+1 counters on a
//! creature you control, that many plus one +1/+1 counters are put on it instead. {R}: Destroy target artifact you
//! control. {W}: Zabaz, the Glimmerwasp gains flying until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ZabazTheGlimmerwasp.ZabazTheGlimmerwaspEffect",
    &[EventType::AddCounters],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::AddCounters || ev.counter.as_deref() != Some("+1/+1") || ev.amount < 1 {
        return false;
    }
    let Some(target) = ev.target else { return false };
    if game.obj(target).controller != cx.controller || !game.has_type(target, CardType::Creature) {
        return false;
    }
    game.resolving_item.as_ref().is_some_and(|item| {
        item.ability.is_some_and(|(k, _)| {
            matches!(
                game.item_def(item).abilities.get(k),
                Some(AbilityDef::TriggeredAbility { on: Trigger::ModularDies, .. })
            )
        })
    })
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(1);
    false
}
