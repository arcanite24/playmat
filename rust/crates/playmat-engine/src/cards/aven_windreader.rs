//! Aven Windreader: "Flying. {1}{U}: Target player reveals the top card of their library."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AvenWindreader.AvenWindreaderEffect", apply)];

/// Reveals the top card of target player's library, if any
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let Some(&card) = game.player(p).library.first() else { return Some(()) };
    let src = cx.source_id();
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: game.obj(src).zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    Some(())
}
