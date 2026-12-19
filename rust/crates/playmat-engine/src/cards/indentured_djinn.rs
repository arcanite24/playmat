//! Indentured Djinn: "When this creature enters, each other player may draw up to three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IndenturedDjinn.IndenturedDjinnEffect", apply)];

/// Each opponent in turn order may draw up to three cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let ctrl = cx.controller();
    for k in 1..game.seats() {
        let p = (ctrl + k) % game.seats();
        if game.player(p).lost {
            continue;
        }
        let n = loop {
            match ask(game, d, p, &Query::Amount { min: 0, max: 3 }) {
                Answer::Int(v) if (0..=3).contains(&v) => break v as usize,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if n > 0 {
            draw(game, p, n);
        }
    }
    Some(())
}
