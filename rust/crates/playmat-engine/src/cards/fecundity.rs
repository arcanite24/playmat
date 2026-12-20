//! Fecundity: "Whenever a creature dies, that creature's controller may draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Fecundity.FecundityEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(died) = cx.obj(0) else { return Some(()) };
    let seat = game.obj(died).controller;
    let q = Query::YesNo { message: "Draw a card?".into() };
    let yes = loop {
        match ask(game, d, seat, &q) {
            Answer::Bool(b) => break b,
            Answer::Stop => return None,
            _ => {}
        }
    };
    if yes {
        draw(game, seat, 1);
    }
    Some(())
}
