//! Shyft: "At the beginning of your upkeep, you may have Shyft become the color or colors of your choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Shyft.ShyftEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let mut colors: Vec<Color> = Vec::new();
    let mut choices: Vec<String> = names.iter().map(|s| (*s).to_string()).collect();
    while !choices.is_empty() {
        let q = Query::Choice { message: "Choose a color".into(), choices: choices.clone() };
        let pick = loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) if choices.contains(&t) => break t,
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        if let Some(idx) = names.iter().position(|n| *n == pick) {
            colors.push(Color::ALL[idx]);
        }
        choices.retain(|c| *c != pick);
        if choices.is_empty() || !choose_use(game, d, you, "Choose another color?")? {
            break;
        }
    }
    let src = cx.source_id();
    let zcc = cx.source.1;
    game.color_overrides.push((src, zcc, colors, false, false));
    Some(())
}
