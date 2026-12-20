//! Bloodspore Thrinax: "Devour 1. Each other creature you control enters with an additional X +1/+1 counters on it,
//! where X is the number of +1/+1 counters on Bloodspore Thrinax."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "BloodsporeThrinax.BloodsporeThrinaxEntersBattlefieldEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

/// Another creature entering under your control.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    id != cx.source && ev.player == cx.controller && game.has_type(id, CardType::Creature)
}

/// Adds +1/+1 counters equal to the number of +1/+1 counters on Bloodspore Thrinax while it is on the battlefield.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(id) = ev.target else { return false };
    if game.obj(cx.source).zone != Zone::Battlefield {
        return false;
    }
    let amount = game.obj(cx.source).counter("+1/+1");
    if amount > 0 {
        add_counters_by(game, id, "+1/+1", amount, Some(cx.controller));
    }
    false
}
