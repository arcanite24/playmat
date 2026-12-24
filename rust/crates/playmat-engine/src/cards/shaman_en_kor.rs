//! Shaman en-Kor: "{0}: The next 1 damage that would be dealt to Shaman en-Kor this turn is dealt to target
//! creature you control instead. {1}{W}: The next time a source of your choice would deal damage to target creature
//! this turn, that damage is dealt to Shaman en-Kor instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ShamanEnKor.ShamanEnKorRedirectFromTargetEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(start)];

/// Keeps target creature at index 0 and appends the chosen source at index 1.
fn start(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(&target) = cx.targets.first() else { return Some(Vec::new()) };
    let mut out = vec![target];
    out.extend(choose_source(game, d, cx)?);
    Some(out)
}

/// Matches the next damage event from the chosen source to the target creature while Shaman en-Kor is on the
/// battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield || cx.left(game, 1) <= 0 || ev.amount <= 0 {
        return false;
    }
    let Some(&(Target::Obj(chosen_src), _)) = cx.targets.get(1) else {
        return false;
    };
    ev.source == Some(chosen_src)
        && cx
            .target_obj(game, 0)
            .is_some_and(|t| game.obj(t).zone == Zone::Battlefield && ev.target == Some(t))
}

/// Redirects that damage to Shaman en-Kor and marks this one-shot shield used.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    cx.set_left(game, 0);
    redirect_damage(game, ev, cx.source);
    true
}
