//! Promise of Bunrei: "When a creature you control dies, sacrifice Promise of Bunrei. If you do, create four 1/1
//! colorless Spirit creature tokens."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("PromiseOfBunrei.PromiseOfBunreiEffect", apply).tokens(&["SpiritToken"])];

/// Sacrifices this permanent and, if it actually left the battlefield, creates four 1/1 Spirit tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let src = cx.source_id();
    let zcc = cx.source.1;
    sacrifice(game, src);
    if game.obj(src).zone != Zone::Battlefield || game.obj(src).zcc != zcc {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 4);
        }
    }
    Some(())
}
