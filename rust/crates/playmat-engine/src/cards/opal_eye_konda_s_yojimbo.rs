//! Opal-Eye, Konda's Yojimbo: "Defender. Bushido 1. {T}: The next time a source of your choice would deal damage this
//! turn, that damage is dealt to Opal-Eye, Konda's Yojimbo instead. {1}{W}: Prevent the next 1 damage that would be
//! dealt to Opal-Eye this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "OpalEyeKondasYojimbo.OpalEyeKondasYojimboRedirectionEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)
.on_start(choose_source)];

/// Matches the next damage event from the chosen source while Opal-Eye is on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(&(Target::Obj(src), src_zcc)) = cx.targets.first() else { return false };
    cx.left(game, 1) > 0
        && ev.amount > 0
        && ev.source == Some(src)
        && game.obj(src).zcc == src_zcc
        && game.obj(cx.source).zone == Zone::Battlefield
}

/// Redirects all of that damage to Opal-Eye and consumes the one-use effect.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    cx.set_left(game, 0);
    redirect_damage(game, ev, cx.source);
    true
}
