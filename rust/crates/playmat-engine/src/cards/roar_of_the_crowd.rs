//! Roar of the Crowd: "Choose a creature type. Roar of the Crowd deals damage to any target equal to the number of
//! permanents you control of the chosen type."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("RoarOfTheCrowd.RoarOfTheCrowdEffect", apply)];

/// Chooses a creature type and deals damage to the target equal to the number of permanents you control of that type.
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
        .filter(|&&id| !game.obj(id).phased_out && game.obj(id).controller == you && game.has_subtype(id, &chosen))
        .count() as i32;
    if count > 0 {
        if let Some(target) = cx.target(0) {
            deal_damage(game, cx.source_id(), target, count, false);
        }
    }
    Some(())
}
