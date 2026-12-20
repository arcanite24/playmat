//! Temporal Extortion: "When you cast Temporal Extortion, any player may pay half their life, rounded up. If a
//! player does, counter Temporal Extortion. Take an extra turn after this one."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("TemporalExtortion.TemporalExtortionCounterSourceEffect", apply)];

/// Lets each living player in turn order starting from the controller choose whether to pay half their life, rounded
/// up, to counter Temporal Extortion.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let n = game.seats();
    for k in 0..n {
        let p = (you + k) % n;
        if game.player(p).lost {
            continue;
        }
        let message = format!("Pay half your life, rounded up to counter {}?", log::object(game, src));
        if choose_use(game, d, p, &message)? {
            let amount = (game.player(p).life as f32 / 2.0).ceil() as i32;
            if amount > 0 {
                lose_life(game, p, amount);
            }
            let on_stack =
                game.stack.iter().any(|i| i.card == src && i.ability.is_none() && i.delayed.is_none());
            if on_stack && !cant_be_countered(game, src) {
                note_countered(game, src, src, you);
                Arc::make_mut(&mut game.stack)
                    .retain(|i| i.card != src || i.ability.is_some() || i.delayed.is_some());
                game.move_to(src, Zone::Graveyard);
            }
        }
    }
    Some(())
}
