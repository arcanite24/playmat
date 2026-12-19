//! Clowning Around: "Create two 1/1 white Clown Robot artifact creature tokens, then roll a six-sided die. If the
//! result is equal to or less than the number of Robots you control, create a 1/1 white Clown Robot artifact creature
//! token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ClowningAround.ClowningAroundEffect", apply).tokens(&["ClownRobotToken"])];

/// Rolls a d6 and creates a Clown Robot token if the result is less than or equal to the number of Robots the
/// controller controls.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let roll = roll_die(game, controller, 6, cx.source_id());
    let robots = game
        .battlefield
        .iter()
        .filter(|&&p| game.obj(p).controller == controller && game.has_subtype(p, "Robot"))
        .count() as i32;
    if roll <= robots {
        if let Some(token) = cx.tokens.first() {
            cx.create_tokens(game, d, token, 1);
        }
    }
    Some(())
}
