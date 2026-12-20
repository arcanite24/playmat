//! Kor Dirge: "All damage that would be dealt this turn to target creature you control by a source of your choice is
//! dealt to another target creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "KorDirge.KorDirgeEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// `init`: stores both creature targets (index 0: from, index 1: to) and the chosen source (index 2).
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(item) = game.resolving_item.clone() else { return Some(Vec::new()) };
    let Some(&t0) = cx.targets.first() else { return Some(Vec::new()) };
    let (Some(&t1), Some(&t1_zcc)) =
        (item.targets.get(1).and_then(|g| g.first()), item.target_zcc.get(1).and_then(|g| g.first()))
    else {
        return Some(Vec::new());
    };
    if let Target::Obj(o) = t1 {
        if game.obj(o).zone != Zone::Battlefield || game.obj(o).zcc != t1_zcc {
            return Some(Vec::new());
        }
    } else {
        return Some(Vec::new());
    }
    let mut out = vec![t0, (t1, t1_zcc)];
    out.extend(choose_source(game, d, cx)?);
    Some(out)
}

/// Matches damage to the first target creature from the chosen source while the second creature remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(&(Target::Obj(src), src_zcc)) = cx.targets.get(2) else { return false };
    ev.source == Some(src)
        && game.obj(src).zcc == src_zcc
        && ev.target.is_some()
        && ev.target == cx.target_obj(game, 0)
        && cx.target_obj(game, 1).is_some_and(|o| game.obj(o).zone == Zone::Battlefield)
}

/// Redirects all of that damage to the second target creature.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(redirect_to) = cx.target_obj(game, 1).filter(|o| game.obj(*o).zone == Zone::Battlefield) else {
        return false;
    };
    redirect_damage(game, ev, redirect_to);
    true
}
