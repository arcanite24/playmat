//! Pack's Disdain: "Choose a creature type. Target creature gets -1/-1 until end of turn for each permanent of the
//! chosen type you control."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PacksDisdain.PacksDisdainEffect", apply)];

/// Prompts the controller to choose a creature type, then gives target creature -1/-1 until end of turn for each
/// permanent of that type the controller controls.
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
    let Some(target) = cx.obj(0) else { return Some(()) };
    if game.obj(target).zone != Zone::Battlefield {
        return Some(());
    }
    let count = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == you && game.has_subtype(p, &chosen))
        .count() as i32;
    if count != 0 {
        boost(game, target, -count, -count, Duration::EndOfTurn);
    }
    Some(())
}
