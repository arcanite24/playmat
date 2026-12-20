//! Jade Monolith: "{1}: The next time a source of your choice would deal damage to target creature this turn, that
//! source deals that damage to you instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "JadeMonolith.JadeMonolithRedirectionEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// `init`: keeps target creature at index 0 and appends the chosen source at index 1.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(&target) = cx.targets.first() else { return Some(Vec::new()) };
    let mut out = vec![target];
    out.extend(choose_source(game, d, cx)?);
    Some(out)
}

/// Matches the next damage event from the chosen source to the target creature.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(&(Target::Obj(src), src_zcc)) = cx.targets.get(1) else { return false };
    cx.left(game, 1) > 0
        && ev.amount > 0
        && ev.source == Some(src)
        && game.obj(src).zcc == src_zcc
        && cx.target_obj(game, 0).is_some_and(|o| game.obj(o).zone == Zone::Battlefield && ev.target == Some(o))
}

/// Redirects all of that damage to this effect's controller and consumes the one-use effect.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(source) = ev.source else { return false };
    let Some(target) = cx.target_obj(game, 0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    if log::kept(game) {
        let line = format!(
            "{}: {} damage redirected from {} to {}",
            game.obj(cx.source).name(),
            ev.amount,
            game.obj(target).name(),
            log::player(cx.controller)
        );
        log::inform(game, line);
    }
    cx.set_left(game, 0);
    game.damage_applied = Some(ev.applied.clone());
    let life = deal_damage(game, source, Target::Player(cx.controller), ev.amount, ev.combat);
    if ev.combat && life > 0 {
        game.redirected_life.push(life);
    }
    true
}
