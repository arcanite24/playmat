//! Rousing of Souls: "Parley - Each player reveals the top card of their library. For each nonland card revealed this
//! way, you create a 1/1 white Spirit creature token with flying. Then each player draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RousingOfSouls.RousingOfSoulsEffect", apply)
    .tokens(&["SpiritWhiteToken"])];

/// Each player reveals the top card of their library; creates a 1/1 white Spirit token with flying for each nonland
/// card revealed this way.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let mut revealed = Vec::new();
    let mut nonland_count = 0i32;
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(card) = game.player(p).library.first().copied() {
            revealed.push((card, Zone::Library));
            if !game.has_type(card, CardType::Land) {
                nonland_count += 1;
            }
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: revealed });
    }
    if let Some(token) = cx.tokens.first().filter(|_| nonland_count > 0) {
        cx.create_tokens(game, d, token, nonland_count);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
