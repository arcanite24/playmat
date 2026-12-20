//! Martyrs of Korlis: "As long as Martyrs of Korlis is untapped, all damage that would be dealt to you by artifacts is dealt to Martyrs of Korlis instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "MartyrsOfKorlis.MartyrsOfKorlisRedirectionEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Damage to you from an artifact while Martyrs of Korlis is untapped on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.player == cx.controller
        && game.obj(cx.source).zone == Zone::Battlefield
        && !game.obj(cx.source).tapped
        && ev.source.is_some_and(|s| {
            let o = game.obj(s);
            (o.zone == Zone::Battlefield || game.lookback.contains(&s)) && game.has_type(s, CardType::Artifact)
        })
}

/// Redirects the damage to Martyrs of Korlis.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    redirect_damage(game, ev, cx.source);
    true
}
