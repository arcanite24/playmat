//! Statecraft: "Prevent all combat damage that would be dealt to and dealt by creatures you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Statecraft.StatecraftPreventionEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

fn is_your_creature(game: &Game, you: Seat, id: ObjId) -> bool {
    game.obj(id).zone == Zone::Battlefield
        && game.obj(id).controller == you
        && game.has_type(id, CardType::Creature)
}

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, true) {
        return false;
    }
    let from_yours = ev.source.is_some_and(|s| is_your_creature(game, cx.controller, s));
    let to_yours = ev.kind == EventType::DamagePermanent
        && ev.target.is_some_and(|t| is_your_creature(game, cx.controller, t));
    from_yours || to_yours
}

fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
