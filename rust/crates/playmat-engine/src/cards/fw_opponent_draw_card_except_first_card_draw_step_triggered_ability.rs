//! `OpponentDrawCardExceptFirstCardDrawStepTriggeredAbility`:
//! "Whenever an opponent draws a card except the first one they draw in each of their draw steps, ..."
//! (Leela, Sevateem Warrior; Xyris, the Writhing Storm)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "OpponentDrawCardExceptFirstCardDrawStepTriggeredAbility",
    "new DrawCardOpponentTriggeredAbility($1, $2, true)/* $0 */",
    except_first_in_draw_step,
)];

/// Matches `DREW_CARD` for an opponent, excluding the first card drawn during that opponent's own draw step.
fn except_first_in_draw_step(game: &Game, t: &StackItem) -> bool {
    let Some(Target::Player(drawer)) = t.targets.first().and_then(|g| g.first()).copied() else {
        return false;
    };
    if drawer == t.controller {
        return false;
    }
    if game.active == Some(drawer) && game.step == Some(Step::Draw) {
        game.player(drawer).drawn_in_draw_step > 1
    } else {
        true
    }
}
