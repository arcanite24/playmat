//! Treva, the Renewer: "Flying. Whenever Treva, the Renewer deals combat damage to a player, you may pay {2}{W}.
//! If you do, choose a color, then you gain 1 life for each permanent of that color."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("TrevaTheRenewer.TrevaTheRenewerEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Prompts the controller to choose a color, informs players, and gains 1 life for each permanent of that color.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = NAMES.iter().map(|n| (*n).to_string()).collect();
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
    if log::kept(game) {
        log::inform(game, format!("{} chooses {}", log::player(you), NAMES[k]));
    }
    let count = game
        .battlefield
        .iter()
        .filter(|&&id| !game.obj(id).phased_out && game.colors(id).contains(&color))
        .count() as i32;
    if count > 0 {
        gain_life(game, you, count);
    }
    Some(())
}
