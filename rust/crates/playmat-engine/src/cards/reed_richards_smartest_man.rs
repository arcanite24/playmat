//! Reed Richards, Smartest Man: "Reach. You have no maximum hand size. The first time you would draw a card each turn
//! except the first card you draw during each of your draw steps, you draw four cards instead."

use super::*;
use crate::state::Step;

pub const HANDLERS: &[Handler] = &[Handler::replacement(
    "ReedRichardsSmartestMan.ReedRichardsSmartestManReplacementEffect",
    &[EventType::DrawCard],
    applies,
    replace,
)];

/// Matches the controller's first draw each turn other than the first card drawn during their own draw step.
fn applies(game: &Game, cx: &StaticCx, ev: &Event) -> bool {
    if ev.player != cx.controller {
        return false;
    }
    let p = game.player(ev.player);
    if game.active == Some(ev.player) && game.step == Some(Step::Draw) && p.drawn_in_draw_step == 0 {
        return false;
    }
    let excepted_draw = u32::from(p.drawn_in_draw_step > 0);
    p.drawn == excepted_draw
}

/// Draws four cards instead.
fn replace(game: &mut Game, cx: &StaticCx, ev: &mut Event) -> bool {
    draw_applied(game, cx.controller, 4, &ev.applied);
    true
}
