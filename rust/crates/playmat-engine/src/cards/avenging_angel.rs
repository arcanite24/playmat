//! Avenging Angel: "When Avenging Angel dies, you may put it on top of its owner's library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AvengingAngel.AvengingAngelEffect", apply)];

/// Moves this card from the graveyard to the top of its owner's library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = cx.source_id();
    let obj = game.obj(src);
    if obj.zone == Zone::Graveyard && !obj.token {
        to_library(game, src, true);
    }
    Some(())
}
