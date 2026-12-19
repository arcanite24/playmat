//! Wash Out: "Return all permanents of the color of your choice to their owners' hands."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("WashOut.WashOutEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Lets the controller choose a color, then returns all permanents of that color to their owners' hands.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let k = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => {
                if let Some(k) = NAMES.iter().position(|n| *n == t) {
                    break k;
                }
            }
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let color = Color::ALL[k];
    let to_return: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&p| !game.obj(p).phased_out && game.colors(p).contains(&color))
        .collect();
    for p in to_return {
        if game.obj(p).zone == Zone::Battlefield {
            game.move_to(p, Zone::Hand);
        }
    }
    Some(())
}
