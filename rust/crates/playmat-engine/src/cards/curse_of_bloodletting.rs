//! Curse of Bloodletting: "Enchant player. If a source would deal damage to enchanted player, it deals double that
//! damage to that player instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "CurseOfBloodletting.CurseOfBloodlettingEffect",
    &[EventType::DamagePlayer],
    applies,
    replace,
)];

/// Damage that would be dealt to the player this Aura is attached to.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    game.attached_player(cx.source) == Some(ev.player)
}

/// `CardUtil.overflowMultiply(event.getAmount(), 2)`
fn replace(_game: &mut Game, _cx: &StaticCx, ev: &mut Event) -> bool {
    ev.amount = ev.amount.saturating_mul(2);
    false
}
