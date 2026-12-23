//! Veteran Bodyguard: "As long as Veteran Bodyguard is untapped, all combat damage that would be dealt to you
//! by unblocked creatures is dealt to Veteran Bodyguard instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "VeteranBodyguard.VeteranBodyguardEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !ev.combat || ev.player != cx.controller {
        return false;
    }
    let src = game.obj(cx.source);
    if src.zone != Zone::Battlefield || src.tapped {
        return false;
    }
    ev.source.is_some_and(|s| {
        let o = game.obj(s);
        o.zone == Zone::Battlefield && o.attacking.is_some() && !o.blocked && game.has_type(s, CardType::Creature)
    })
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    redirect_damage(game, ev, cx.source);
    true
}
