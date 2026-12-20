//! Selvala's Enforcer: "Parley - When Selvala's Enforcer enters, each player reveals the top card of their library. For
//! each nonland card revealed this way, put a +1/+1 counter on Selvala's Enforcer. Then each player draws a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SelvalasEnforcer.SelvalasEnforcerEffect", apply)];

/// Each living player reveals the top card of their library; puts one +1/+1 counter on the source per nonland card
/// revealed. (The following draw-all effect is handled separately by the ability's second effect.)
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let zcc = game.obj(src).zcc;
    let mut revealed = Vec::new();
    let mut nonland = 0i32;
    for i in 0..game.seats() {
        let p = (you + i) % game.seats();
        if game.player(p).lost {
            continue;
        }
        if let Some(card) = game.player(p).library.first().copied() {
            revealed.push((card, Zone::Library));
            if !game.has_type(card, CardType::Land) {
                nonland += 1;
            }
        }
    }
    if !revealed.is_empty() {
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: revealed });
    }
    if nonland > 0 && cx.source_on_battlefield(game) {
        put_counters(game, src, "+1/+1", nonland, you);
    }
    Some(())
}
