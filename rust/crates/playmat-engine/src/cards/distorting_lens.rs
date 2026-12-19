//! Distorting Lens: "{T}: Target permanent becomes the color of your choice until end of turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DistortingLens.ChangeColorEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let Some(chosen) = cx.obj(0) else {
        return Some(());
    };
    let names = ["White", "Blue", "Black", "Red", "Green"];
    let choices: Vec<String> = names.iter().map(|s| s.to_string()).collect();
    let q = Query::Choice { message: "Choose a color".into(), choices: choices.clone() };
    let pick = loop {
        match ask(game, d, cx.controller(), &q) {
            Answer::Text(t) if choices.contains(&t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
    };
    let idx = names.iter().position(|n| *n == pick).unwrap_or(0);
    let color = crate::card::Color::ALL[idx];
    let zcc = game.obj(chosen).zcc;
    game.color_overrides.push((chosen, zcc, vec![color], false, true));
    Some(())
}
