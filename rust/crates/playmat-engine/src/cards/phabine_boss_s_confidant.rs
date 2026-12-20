//! Phabine, Boss's Confidant: "Parley - At the beginning of combat on your turn, each player reveals the top card of
//! their library. For each land card revealed this way, you create a 1/1 green and white Citizen creature token. Then
//! creatures you control get +1/+1 until end of turn for each nonland card revealed this way. Then each player draws a
//! card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PhabineBosssConfidant.PhabineBosssConfidantParleyEffect", apply)
    .tokens(&["CitizenGreenWhiteToken"])];

/// Each player reveals the top card of their library; creates a 1/1 green and white Citizen token per land revealed,
/// then boosts creatures the controller controls by +1/+1 until end of turn per nonland card revealed.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let mut revealed = Vec::new();
    let mut land_count = 0i32;
    let mut nonland_count = 0i32;
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(card) = game.player(p).library.first().copied() {
            revealed.push((card, Zone::Library));
            if game.has_type(card, CardType::Land) {
                land_count += 1;
            } else {
                nonland_count += 1;
            }
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: revealed });
    }
    if let Some(token) = cx.tokens.first().filter(|_| land_count > 0) {
        cx.create_tokens(game, d, token, land_count);
        if d.stopped() {
            return None;
        }
    }
    if nonland_count > 0 {
        let creatures: Vec<ObjId> = game
            .battlefield
            .iter()
            .copied()
            .filter(|&perm| game.obj(perm).controller == you && game.has_type(perm, CardType::Creature))
            .collect();
        for c in creatures {
            boost(game, c, nonland_count, nonland_count, Duration::EndOfTurn);
        }
    }
    Some(())
}
