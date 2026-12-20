//! Sibilant Spirit: "Whenever Sibilant Spirit attacks, defending player may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("SibilantSpirit.SibilantSpiritEffect", apply)];

/// Lets the defending player choose whether to draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let defender = cx
        .player(0)
        .or_else(|| game.obj(cx.source_id()).attacking)
        .unwrap_or_else(|| game.opponent(cx.controller()));
    if !game.player(defender).lost && choose_use(game, d, defender, "Draw a card?")? {
        draw(game, defender, 1);
    }
    Some(())
}
