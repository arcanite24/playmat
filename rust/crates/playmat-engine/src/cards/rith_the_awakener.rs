//! Rith, the Awakener: "Flying. Whenever Rith, the Awakener deals combat damage to a player, you may pay {2}{G}. If you
//! do, choose a color, then create a 1/1 green Saproling creature token for each permanent of that color."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("RithTheAwakener.RithTheAwakenerEffect", apply).tokens(&["SaprolingToken"])];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Chooses a color, counts permanents of that color on the battlefield, and creates that many Saproling tokens.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose a color".into(), choices: choices.clone() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let color = match chosen.as_str() {
        "White" => Color::W,
        "Blue" => Color::U,
        "Black" => Color::B,
        "Red" => Color::R,
        _ => Color::G,
    };
    if log::kept(game) {
        log::inform(game, format!("{} chooses {}", log::player(you), chosen));
    }
    let count = game
        .battlefield
        .iter()
        .filter(|&&id| !game.obj(id).phased_out && game.colors(id).contains(&color))
        .count() as i32;
    if count > 0 {
        cx.create_tokens(game, d, &cx.tokens[0], count);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
