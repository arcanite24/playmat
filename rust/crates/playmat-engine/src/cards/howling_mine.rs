//! Howling Mine: "At the beginning of each player's draw step, if Howling Mine is untapped, that player draws an
//! additional card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "HowlingMine.HowlingMineAbility",
    "new BeginningOfDrawTriggeredAbility(TargetController.ANY, new DrawCardTargetEffect(1), false)",
    source_untapped,
)];

/// Intervening "if": checked both when triggering and when resolving.
fn source_untapped(game: &Game, item: &StackItem) -> bool {
    let o = game.obj(item.card);
    o.zone == Zone::Battlefield && !o.tapped
}
