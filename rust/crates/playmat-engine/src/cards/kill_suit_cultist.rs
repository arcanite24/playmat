//! Kill-Suit Cultist: "Kill-Suit Cultist attacks each combat if able. {B}, Sacrifice Kill-Suit Cultist: The next time
//! damage would be dealt to target creature this turn, destroy that creature instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "KillSuitCultist.KillSuitCultistEffect",
    &[EventType::DamagePermanent],
    applies,
    replace,
)];

/// Matches the next damage event (preventable or not) that would be dealt to the targeted creature.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::DamagePermanent
        && cx.left(game, 1) > 0
        && cx.target_obj(game, 0).is_some_and(|t| ev.target == Some(t) && game.obj(t).zone == Zone::Battlefield)
}

/// Consumes the replacement, destroys the creature instead, and prevents the damage event.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let Some(target) = ev.target else { return false };
    if game.obj(target).zone != Zone::Battlefield {
        return false;
    }
    cx.set_left(game, 0);
    destroy_with(game, target, false);
    true
}
