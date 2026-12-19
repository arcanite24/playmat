//! Prophecy: "Reveal the top card of target opponent's library. If it's a land, you gain 1 life. Then that player
//! shuffles."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Prophecy.ProphecyEffect", apply)];

/// Reveals the top card of the targeted opponent's library, gains 1 life if it is a land, then shuffles that library.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let target = cx.player(0)?;
    if let Some(&card) = game.player(target).library.first() {
        let zcc = game.obj(cx.source_id()).zcc;
        game.revealed.push(crate::state::Revealed {
            source: cx.source_id(),
            zcc,
            paren: false,
            cards: vec![(card, Zone::Library)],
        });
        if game.has_type(card, CardType::Land) {
            gain_life(game, cx.controller(), 1);
        }
        let mut library = std::mem::take(&mut game.player_mut(target).library);
        game.rng.shuffle(&mut library);
        game.player_mut(target).library = library;
    }
    Some(())
}
