//! Gloom Surgeon: "If combat damage would be dealt to Gloom Surgeon, prevent that damage and exile that many cards
//! from the top of your library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "GloomSurgeon.GloomSurgeonEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Preventable combat damage to Gloom Surgeon while it is on the battlefield.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    game.obj(cx.source).zone == Zone::Battlefield && ev.target == Some(cx.source) && cx.preventable(ev, true)
}

/// Prevents the combat damage and exiles that many cards from the top of its controller's library.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let damage = ev.amount;
    cx.prevent(ev, i32::MAX);
    if damage > 0 {
        let cards: Vec<ObjId> = game.player(cx.controller).library.iter().take(damage as usize).copied().collect();
        for c in cards {
            game.move_to(c, Zone::Exile);
        }
    }
    false
}
