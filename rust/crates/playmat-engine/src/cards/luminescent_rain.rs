//! Luminescent Rain: "Choose a creature type. You gain 2 life for each permanent you control of that type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("LuminescentRain.LuminescentRainEffect", apply)];

/// Chooses a creature type and gains 2 life for each permanent the controller controls of that type.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let q = Query::Choice { message: "Choose a creature type".into(), choices: Vec::new() };
    let chosen = loop {
        match ask(game, d, you, &q) {
            Answer::Text(t) => break t,
            Answer::Stop => return None,
            _ => {}
        }
        if d.stopped() {
            return None;
        }
    };
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.has_subtype(p, &chosen))
        .count() as i32;
    if count > 0 {
        gain_life(game, you, count * 2);
    }
    Some(())
}
