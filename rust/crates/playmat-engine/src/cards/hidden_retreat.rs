//! Hidden Retreat: "Put a card from your hand on top of your library: Prevent all damage that would be dealt by
//! target instant or sorcery spell this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "HiddenRetreat.HiddenRetreatEffect",
    &[EventType::DamagePlayer, EventType::DamagePermanent],
    applies,
    replace,
)];

/// Applies to preventable damage dealt by the targeted instant or sorcery spell.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if !cx.preventable(ev, false) || ev.amount <= 0 {
        return false;
    }
    let Some(target) = cx.target_obj(game, 0) else { return false };
    if ev.source != Some(target) {
        return false;
    }
    let o = game.obj(target);
    o.def.is(CardType::Instant) || o.def.is(CardType::Sorcery)
}

/// Prevents all damage from the targeted spell.
fn replace(_game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    cx.prevent(ev, i32::MAX);
    false
}
