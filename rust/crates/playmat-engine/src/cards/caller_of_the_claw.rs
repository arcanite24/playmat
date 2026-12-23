//! Caller of the Claw: "When Caller of the Claw enters, create a 2/2 green Bear creature token for each
//! nontoken creature put into your graveyard from the battlefield this turn."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("CallerOfTheClaw.CallerOfTheClawDynamicValue", nontoken_died_owned)];

fn nontoken_died_owned(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch
        .left_battlefield
        .iter()
        .filter(|l| l.died && l.owner == you && l.creature && !l.token)
        .count() as i32
}
