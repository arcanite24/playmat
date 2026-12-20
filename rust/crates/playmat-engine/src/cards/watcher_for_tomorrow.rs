//! Watcher for Tomorrow: "Hideaway 4. Watcher for Tomorrow enters tapped. When Watcher for Tomorrow leaves the
//! battlefield, put the exiled card into its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("WatcherForTomorrow.WatcherForTomorrowEffect", apply)];

/// Returns the card exiled with Watcher for Tomorrow to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    return_from_exile_for_source(game, d, cx.source, "hand");
    Some(())
}
