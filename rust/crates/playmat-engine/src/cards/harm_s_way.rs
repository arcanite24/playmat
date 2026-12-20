//! Harm's Way: "The next 2 damage that a source of your choice would deal to you and/or permanents you control this
//! turn is dealt to any target instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HarmsWay.HarmsWayPreventDamageTargetEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(choose_damage_source)];

/// Keeps the spell's destination target at index 0 and stores the chosen damage source at index 1.
fn choose_damage_source(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let mut targets = cx.targets.to_vec();
    let chosen = choose_source(game, d, cx)?;
    targets.extend(chosen);
    Some(targets)
}

/// Damage from the chosen source to you or a permanent you control while up to 2 damage remains to redirect.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, 2) <= 0 || ev.amount <= 0 {
        return false;
    }
    let Some((chosen_target, _)) = cx.targets.get(1) else { return false };
    if ev.source.map(Target::Obj).as_ref() != Some(chosen_target) {
        return false;
    }
    if cx.targets.is_empty() {
        return false;
    }
    match ev.kind {
        EventType::DamagePlayer => ev.player == cx.controller,
        EventType::DamagePermanent => ev
            .target
            .is_some_and(|t| game.obj(t).zone == Zone::Battlefield && game.obj(t).controller == cx.controller),
        _ => false,
    }
}

/// Redirects up to the remaining shield amount (initially 2) to the spell's target.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let rem = cx.left(game, 2);
    if rem <= 0 || ev.amount <= 0 {
        return false;
    }
    let dest = match cx.targets.first() {
        Some((Target::Player(p), _)) if !game.player(*p).lost => Target::Player(*p),
        Some((Target::Obj(o), zcc)) if game.obj(*o).zone == Zone::Battlefield && game.obj(*o).zcc == *zcc => {
            Target::Obj(*o)
        }
        _ => return false,
    };
    let take = ev.amount.min(rem);
    cx.set_left(game, rem - take);
    if let Some(src) = ev.source {
        if log::kept(game) {
            let dst_name = match dest {
                Target::Player(p) => log::player(p),
                Target::Obj(o) => game.obj(o).name().to_string(),
            };
            let from_name = match ev.target {
                Some(t) => game.obj(t).name().to_string(),
                None => log::player(ev.player),
            };
            let line = format!(
                "{}: redirected {} damage from {} to {}",
                game.obj(cx.source).name(),
                take,
                from_name,
                dst_name
            );
            log::inform(game, line);
        }
        game.damage_applied = Some(ev.applied.clone());
        let life = deal_damage(game, src, dest, take, ev.combat);
        if ev.combat && life > 0 {
            game.redirected_life.push(life);
        }
    }
    if take >= ev.amount {
        ev.amount = 0;
        true
    } else {
        ev.amount -= take;
        false
    }
}
