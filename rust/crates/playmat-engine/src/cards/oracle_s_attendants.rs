//! Oracle's Attendants: "{T}: All damage that would be dealt to target creature this turn by a source of your
//! choice is dealt to Oracle's Attendants instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "OraclesAttendants.OraclesAttendantsReplacementEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(choose_with_target)];

/// Keeps the resolving ability's target creature at index 0 and appends the chosen damage source at index 1
fn choose_with_target(game: &mut Game, d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let Some(target) = cx.targets.first().copied() else { return Some(Vec::new()) };
    let chosen = choose_source(game, d, cx)?;
    let Some(source_target) = chosen.first().copied() else { return Some(Vec::new()) };
    Some(vec![target, source_target])
}

/// Damage to the target creature from the chosen source while Oracle's Attendants is on the battlefield
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePermanent {
        return false;
    }
    let Some(t) = cx.target_obj(game, 0) else { return false };
    let Some((Target::Obj(src), src_zcc)) = cx.targets.get(1) else { return false };
    ev.target == Some(t)
        && ev.source == Some(*src)
        && game.obj(*src).zcc == *src_zcc
        && game.obj(cx.source).zone == Zone::Battlefield
        && !ev.applied.contains(&cx.source)
}

/// Redirects all of that damage to Oracle's Attendants
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    redirect_damage(game, ev, cx.source);
    true
}
