//! Circle of Solace: "As Circle of Solace enters, choose a creature type. {1}{W}: The next time a creature of the
//! chosen type would deal damage to you this turn, prevent that damage."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::replacement("CircleOfSolace.CircleOfSolaceEffect", &[EventType::DamagePlayer], applies, replace)];

/// The next preventable damage that a creature of the chosen type on the battlefield would deal to you this turn.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if cx.left(game, 1) <= 0 || !cx.preventable(ev, false) || ev.player != cx.controller || ev.amount <= 0 {
        return false;
    }
    let Some(s) = ev.source else { return false };
    let Some(chosen) = game.obj(cx.source).chosen_type.as_deref() else { return false };
    game.obj(s).zone == Zone::Battlefield && game.has_type(s, CardType::Creature) && game.has_subtype(s, chosen)
}

/// Prevents all of that damage and consumes the effect.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    cx.set_left(game, 0);
    false
}
