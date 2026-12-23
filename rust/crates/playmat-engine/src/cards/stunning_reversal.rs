//! Stunning Reversal: "The next time you would lose the game this turn, instead draw seven cards and your life total
//! becomes 1."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "StunningReversal.StunningReversalEffect",
    &[EventType::Loses],
    applies,
    replace,
)];

/// Applies when the controller would lose the game.
fn applies(_game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    ev.kind == EventType::Loses && ev.player == cx.controller
}

/// Draws seven cards, sets the controller's life total to 1, removes this one-shot replacement, and prevents the loss.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    let p = ev.player;
    draw(game, p, 7);
    let old = game.player(p).life;
    if 1 > old {
        gain_life(game, p, 1 - old);
    } else if 1 < old {
        lose_life(game, p, old - 1);
    }
    game.card_statics.retain(|r| !(r.source == cx.source && r.timestamp == cx.timestamp));
    true
}
