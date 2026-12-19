//! Lashknife Barrier: "When Lashknife Barrier enters, draw a card. If a source would deal damage to a creature you
//! control, it deals that much damage minus 1 to that creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "LashknifeBarrier.LashknifeBarrierEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.target.is_some_and(|t| {
        game.obj(t).zone == Zone::Battlefield
            && game.has_type(t, CardType::Creature)
            && game.obj(t).controller == cx.controller
    })
}

fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_sub(1);
    false
}
