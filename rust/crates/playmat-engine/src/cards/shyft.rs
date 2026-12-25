//! Shyft: "At the beginning of your upkeep, you may have Shyft become the color or colors of your choice."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("Shyft.ShyftEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let choices: Vec<String> = names.iter().map(|s| (*s).to_string()).collect();
    let q = Query::Choice { message: "Choose color".into(), choices };
    let mut colors: Vec<Color> = Vec::new();
    for i in 0..5 {
        if i > 0 && !choose_use(game, d, you, "Choose another color?")? {
            break;
        }
        let pick = loop {
            match ask(game, d, you, &q) {
                Answer::Text(t) => {
                    if let Some(idx) = names.iter().position(|n| *n == t) {
                        break idx;
                    }
                }
                Answer::Stop => return None,
                _ => {}
            }
            if d.stopped() {
                return None;
            }
        };
        let c = Color::ALL[pick];
        if !colors.contains(&c) {
            colors.push(c);
        }
    }
    let src = cx.source_id();
    let zcc = cx.source.1;
    game.color_overrides.push((src, zcc, colors, false, false));
    Some(())
}
