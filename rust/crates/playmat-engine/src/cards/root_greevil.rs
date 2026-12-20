//! Root Greevil: "{2}{G}, {T}, Sacrifice Root Greevil: Destroy all enchantments of the color of your choice."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("RootGreevil.RootGreevilEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Chooses a color and destroys all enchantments of that color on the battlefield.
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
    let targets: Vec<ObjId> = game
        .battlefield
        .iter()
        .copied()
        .filter(|&id| {
            !game.obj(id).phased_out && game.has_type(id, CardType::Enchantment) && game.colors(id).contains(&color)
        })
        .collect();
    for id in targets {
        if game.obj(id).zone == Zone::Battlefield {
            destroy(game, id);
        }
    }
    Some(())
}
