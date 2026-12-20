//! The Raven's Warning:
//! - I: Create a 1/1 blue Bird creature token with flying. You gain 2 life.
//! - II: Whenever one or more creatures you control with flying deal combat damage to a player this turn, look at that
//!   player's hand and draw a card.
//! - III: You may put a card you own from outside the game on top of your library.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::trigger(
        "TheRavensWarning.TheRavensWarningTriggeredAbility",
        "new OneOrMoreCombatDamagePlayerTriggeredAbility(Zone.BATTLEFIELD, new TheRavensWarningEffect(), StaticFilters.FILTER_CREATURE_FLYING, SetTargetPointer.PLAYER, false)",
        any_batch,
    ),
    Handler::effect("TheRavensWarning.TheRavensWarningEffect", look_and_draw)
        .effects(&["new LookAtTargetPlayerHandEffect()", "new DrawCardSourceControllerEffect(1)"]),
];

/// Runs the chapter II delayed trigger's effects in Java order: look at the damaged player's hand, then draw a card.
fn look_and_draw(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    cx.run(game, d, cx.effects);
    if d.stopped() {
        return None;
    }
    Some(())
}
