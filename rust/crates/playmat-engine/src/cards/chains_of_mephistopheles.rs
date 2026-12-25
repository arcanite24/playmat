//! Chains of Mephistopheles: "If a player would draw a card except the first one they draw in each of their draw
//! steps, that player discards a card instead. If the player discards a card this way, they draw a card. If the
//! player doesn't discard a card this way, they mill a card."

use super::*;
use crate::state::Step;

pub const HANDLERS: &[Handler] = &[Handler::replacement_d(
    "ChainsOfMephistopheles.ChainsOfMephistophelesReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace_d,
)];

fn applies(game: &Game, _cx: &StaticCx, ev: &Event) -> bool {
    if game.active != Some(ev.player) || game.step != Some(Step::Draw) {
        return true;
    }
    game.player(ev.player).drawn_in_draw_step > 0
}

fn replace_d(game: &mut Game, d: &mut dyn Decider, _cx: &StaticCx, ev: &mut Event) -> Option<bool> {
    let seat = ev.player;
    if game.player(seat).hand.is_empty() {
        mill_cards(game, seat, 1);
        return Some(true);
    }
    discard(game, d, seat, 1);
    if d.stopped() {
        return None;
    }
    // Player keeps the draw event after discarding a card.
    Some(false)
}
