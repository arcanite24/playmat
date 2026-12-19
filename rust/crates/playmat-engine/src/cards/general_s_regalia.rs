//! General's Regalia: "{3}: The next time a source of your choice would deal damage to you this turn, that damage
//! is dealt to target creature you control instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GeneralsRegalia.GeneralsRegaliaEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(start)];

/// `init`: keeps the targeted creature you control at index 0 and appends the chosen source at index 1.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(&target) = cx.targets.first() else { return Some(Vec::new()) };
    let mut out = vec![target];
    out.extend(choose_source(game, d, cx)?);
    Some(out)
}

/// Matches the next damage event to the controller from the chosen source while the target creature remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(&(Target::Obj(src), src_zcc)) = cx.targets.get(1) else { return false };
    cx.left(game, 1) > 0
        && ev.player == cx.controller
        && ev.source == Some(src)
        && game.obj(src).zcc == src_zcc
        && cx.target_obj(game, 0).is_some_and(|o| game.obj(o).zone == Zone::Battlefield)
}

/// Redirects all of that damage to the target creature and marks the one-use effect spent.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(creature) = cx.target_obj(game, 0).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    cx.set_left(game, 0);
    redirect_damage(game, ev, creature);
    true
}
