//! Weathered Bodyguards: "As long as Weathered Bodyguards is untapped, all combat damage that would be dealt to you
//! by unblocked creatures is dealt to Weathered Bodyguards instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "WeatheredBodyguards.WeatheredBodyguardsEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller || !ev.combat || ev.amount <= 0 {
        return false;
    }
    let me = game.obj(cx.source);
    if me.zone != Zone::Battlefield || me.tapped {
        return false;
    }
    ev.source.is_some_and(|s| {
        let att = game.obj(s);
        att.attacking.is_some() && !att.blocked
    })
}

fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    redirect_damage(game, ev, cx.source);
    ev.amount = 0;
    true
}
