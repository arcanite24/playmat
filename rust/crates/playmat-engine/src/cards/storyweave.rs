//! Storyweave: "Choose one:
//! - Put two +1/+1 counters on target creature you control.
//! - Put two lore counters on target Saga you control. The next time one or more enchantment creatures enter the
//!   battlefield under your control this turn, each enters with two additional +1/+1 counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "Storyweave.StoryweaveReplacementEffect",
    &[EventType::EntersBattlefield],
    applies,
    replace,
)];

/// Applies once this turn when an enchantment creature enters under your control.
/// Matches `StoryweaveWatcher` in Java, which increments per `ENTERS_THE_BATTLEFIELD` event of an enchantment creature.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    let Some(id) = ev.target else { return false };
    cx.left(game, 1) > 0
        && ev.player == cx.controller
        && game.has_type(id, CardType::Enchantment)
        && game.has_type(id, CardType::Creature)
}

/// Puts two additional +1/+1 counters on the entering enchantment creature and consumes the replacement effect.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    if let Some(id) = ev.target {
        add_counters_by(game, id, "+1/+1", 2, Some(cx.controller));
        cx.set_left(game, 0);
    }
    false
}
