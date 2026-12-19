//! Reflect Damage: "The next time a source of your choice would deal damage this turn, that damage is dealt to
//! that source's controller instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ReflectDamage.ReflectDamageEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(choose_source_resolving)];

/// `TargetSource.choose`, including the resolving spell itself if still on Java's stack (`game.resolving`).
fn choose_source_resolving(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut can: Vec<ObjId> = game.stack.iter().filter(|i| i.ability.is_none()).map(|i| i.card).collect();
    if let Some((at, card)) = game.resolving {
        if !can.contains(&card) {
            can.insert(at.min(can.len()), card);
        }
    }
    can.extend(game.battlefield.iter().copied());
    for p in 0..game.seats() {
        can.extend(game.player(p).graveyard.iter().copied());
    }
    can.extend(game.exile.iter().copied());
    can.dedup();
    if can.is_empty() {
        return Some(Vec::new());
    }
    let chosen = choose_cards(game, d, cx.controller, &can, &can, 1, 1, "source of your choice")?;
    Some(chosen.into_iter().map(|o| (Target::Obj(o), game.obj(o).zcc)).collect())
}

/// `game.getControllerId(id)`: a spell's controller on or resolving from the stack, else the object's controller.
fn source_controller(game: &Game, id: ObjId) -> Seat {
    game.resolving_item
        .as_ref()
        .filter(|i| i.card == id && i.ability.is_none() && i.delayed.is_none())
        .or_else(|| game.stack.iter().rev().find(|i| i.card == id && i.ability.is_none() && i.delayed.is_none()))
        .map_or(game.obj(id).controller, |i| i.controller)
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.applied.contains(&cx.source) || cx.left(game, 1) <= 0 {
        return false;
    }
    let Some((Target::Obj(chosen), zcc)) = cx.targets.first() else { return false };
    matches!(ev.kind, EventType::DamagePlayer | EventType::DamagePermanent)
        && ev.source == Some(*chosen)
        && game.obj(*chosen).zcc == *zcc
}

/// Redirects all of the damage from the chosen source to that source's controller, once (`ONE_USAGE_ABSOLUTE`).
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(source) = ev.source else { return false };
    cx.set_left(game, 0);
    let controller = source_controller(game, source);
    let mut applied = ev.applied.clone();
    if !applied.contains(&cx.source) {
        applied.push(cx.source);
    }
    game.damage_applied = Some(applied);
    let life = deal_damage(game, source, Target::Player(controller), ev.amount, ev.combat);
    if ev.combat && life > 0 {
        game.redirected_life.push(life);
    }
    true
}
