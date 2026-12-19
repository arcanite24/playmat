//! Beacon of Destiny: "{T}: The next time a source of your choice would deal damage to you this turn, that damage is
//! dealt to Beacon of Destiny instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BeaconOfDestiny.BeaconOfDestinyEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)
.on_start(choose_source)];

/// Matches the next damage from the chosen source to the ability's controller while Beacon of Destiny is on the
/// battlefield (`UsageType.ONE_USAGE_ABSOLUTE`).
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.kind != EventType::DamagePlayer || ev.player != cx.controller || cx.left(game, 1) <= 0 {
        return false;
    }
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let Some((Target::Obj(chosen), zcc)) = cx.targets.first() else {
        return false;
    };
    ev.source == Some(*chosen) && game.obj(*chosen).zcc == *zcc
}

/// Redirects that damage to Beacon of Destiny and consumes the one-shot replacement.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    cx.set_left(game, 0);
    redirect_damage(game, ev, cx.source);
    true
}
