//! Hazduhr the Abbot: "{X}, {T}: The next X damage that would be dealt this turn to target white creature you control
//! is dealt to Hazduhr the Abbot instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HazduhrTheAbbot.HazduhrTheAbbotRedirectDamageEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)
.args(&["duration"])
.on_start(start)];

/// `init`: stores X from the resolving ability and keeps the targeted white creature you control.
fn start(game: &mut Game, _d: &mut dyn Decider, cx: &StaticCx) -> Option<Vec<(Target, u32)>> {
    let x = game.resolving_item.as_ref().map_or(0, |i| i.x.max(0));
    cx.set_left(game, x);
    Some(cx.targets.iter().take(1).copied().collect())
}

/// Matches damage to the targeted creature while Hazduhr is on the battlefield and shield amount remains.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    cx.left(game, 0) > 0
        && ev.amount > 0
        && game.obj(cx.source).zone == Zone::Battlefield
        && ev.target.is_some()
        && ev.target == cx.target_obj(game, 0)
}

/// Redirects up to the remaining X damage to Hazduhr the Abbot.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let left = cx.left(game, 0);
    if left <= 0 || ev.amount <= 0 {
        return false;
    }
    let n = ev.amount.min(left);
    cx.set_left(game, left - n);
    let mut part = ev.clone();
    part.amount = n;
    redirect_damage(game, &part, cx.source);
    if n >= ev.amount {
        true
    } else {
        ev.amount -= n;
        false
    }
}
