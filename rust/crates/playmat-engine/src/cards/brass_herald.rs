//! Brass Herald: "When Brass Herald enters, reveal the top four cards of your library. Put all creature cards of the
//! chosen type revealed this way into your hand and the rest on the bottom of your library in any order."

use super::*;
use crate::card::{Amount, Filter, Pred};

pub const HANDLERS: &[Handler] = &[Handler::effect("BrassHerald.BrassHeraldEntersEffect", apply)];

/// Reveals the top four cards of the controller's library using `RevealLibraryPutIntoHandEffect(4, filter, LIBRARY)`
/// where `filter` has `ChosenSubtypePredicate.TRUE` (matching XMage Java's exact filter and default `anyOrder = true`).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let e = EffectDef::RevealLibraryPutIntoHandEffect {
        amount: Amount::Fixed(4),
        filter: Filter(vec![Pred::ChosenSubtype { v: true }]),
        graveyard: false,
        any_order: true,
    };
    cx.run(game, d, &[e]);
    (!d.stopped()).then_some(())
}
