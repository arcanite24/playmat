//! Scuttlemutt: "{T}: Add one mana of any color. {T}: Target creature becomes the color or colors of your choice
//! until end of turn."
//! Framework handler for `BecomesColorOrColorsTargetEffect`.

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("BecomesColorOrColorsTargetEffect", apply).args(&["duration"])];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Lets the controller choose one to five colors (`"Choose another color?"` after the first), then overrides the
/// target permanent's colors for the given duration.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let choices: Vec<String> = NAMES.iter().map(|n| n.to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let mut colors: Vec<Color> = Vec::new();
    for i in 0..5 {
        if i > 0 && !choose_use(game, d, you, "Choose another color?")? {
            break;
        }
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
        let c = Color::ALL[k];
        if !colors.contains(&c) {
            colors.push(c);
        }
    }
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    let eot = cx.args.first().is_some_and(|a| a.trim() == "Duration.EndOfTurn");
    game.color_overrides.push((target, zcc, colors, false, eot));
    Some(())
}
