//! Rocco, Street Chef: "At the beginning of your end step, each player exiles the top card of their library. Until
//! your next end step, each player may play the card they exiled this way."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RoccoStreetChef.RoccoStreetChefEffect", apply)];

/// Each player exiles the top card of their library and may play it until the controller's next end step.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let yours = game.active == Some(you);
    let until = if yours && !matches!(game.step, Some(Step::EndTurn | Step::Cleanup)) {
        game.turn
    } else if yours {
        game.turn + game.seats() as u32
    } else {
        game.turn + 1
    };
    let seats = game.seats();
    for offset in 0..seats {
        let p = (you + offset) % seats;
        let Some(card) = game.player(p).library.first().copied() else { continue };
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            let o = game.obj_mut(card);
            o.may_play = Some((p, until));
            o.may_play_end_step = true;
            o.may_play_while = None;
        }
    }
    Some(())
}
