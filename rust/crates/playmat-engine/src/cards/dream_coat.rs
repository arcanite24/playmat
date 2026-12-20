//! Dream Coat: "{0}: Enchanted creature becomes the color or colors of your choice. Activate this ability only once
//! each turn."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] = &[Handler::effect("DreamCoat.BecomesColorOrColorsEnchantedEffect", apply)];

const NAMES: [&str; 5] = ["White", "Blue", "Black", "Red", "Green"];

/// Lets the controller choose one to five colors (`"Choose another color?"` after the first), then permanently
/// overrides the enchanted creature's colors while it remains on the battlefield.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let attached = game.attached(src).or_else(|| game.obj(src).lki_attached_to.map(|(id, _)| id));
    let Some(target) = attached else { return Some(()) };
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
        if log::kept(game) {
            let line = format!("{}: Player {} has chosen {}", game.obj(target).name(), you, NAMES[k]);
            log::inform(game, line);
        }
        let c = Color::ALL[k];
        if !colors.contains(&c) {
            colors.push(c);
        }
    }
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let zcc = game.obj(target).zcc;
    game.color_overrides.push((target, zcc, colors, false, false));
    Some(())
}
