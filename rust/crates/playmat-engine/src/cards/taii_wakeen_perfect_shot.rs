//! Taii Wakeen, Perfect Shot: "Whenever a source you control deals noncombat damage to a creature equal to that
//! creature's toughness, draw a card.
//! {X}, {T}: If a source you control would deal noncombat damage to a permanent or player this turn, it deals that
//! much damage plus X instead."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TaiiWakeenPerfectShot.TaiiWakeenPerfectShotTriggeredAbility",
        "new DealtDamageAnyTriggeredAbility(new DrawCardSourceControllerEffect(1), StaticFilters.FILTER_PERMANENT_CREATURE, SetTargetPointer.PERMANENT, false)",
        exact_noncombat_lethal,
    ),
    Handler::replacement(
        "TaiiWakeenPerfectShot.TaiiWakeenPerfectShotEffect",
        &[EventType::DamagePlayer, EventType::DamagePermanent],
        applies,
        replace,
    )
    .on_start(save_x),
];

/// Checks that the latest damage event to the targeted creature was noncombat, from a source you control,
/// and equal to that creature's toughness.
fn exact_noncombat_lethal(game: &Game, item: &StackItem) -> bool {
    if game.resolving_item.as_ref().is_some_and(|r| r.card == item.card && r.ability == item.ability) {
        return true;
    }
    let Some(&Target::Obj(damaged)) = item.targets.first().and_then(|ts| ts.first()) else { return false };
    let Some(&damaged_zcc) = item.target_zcc.first().and_then(|zs| zs.first()) else { return false };
    if game.obj(damaged).zone != Zone::Battlefield || !game.has_type(damaged, CardType::Creature) {
        return false;
    }
    let target = Target::Obj(damaged);
    let Some(seen) = game.watch.damage.iter().rev().find(|d| d.to == target && d.to_zcc == damaged_zcc) else {
        return false;
    };
    !seen.combat && seen.source_controller == item.controller && seen.amount == game.power_toughness(damaged).1
}

/// Captures the activated ability's X value when the replacement effect starts resolving.
fn save_x(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let x = game.resolving_item.as_ref().map_or(0, |item| item.x);
    cx.set_left(game, x);
    Some(Vec::new())
}

/// Applies to noncombat damage dealt by a source you control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    !ev.combat && ev.source.is_some_and(|s| game.obj(s).controller == cx.controller)
}

/// Adds the stored X to the damage amount.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_add(cx.left(game, 0));
    false
}
