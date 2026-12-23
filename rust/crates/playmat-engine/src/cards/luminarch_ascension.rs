//! Luminarch Ascension:
//! - "At the beginning of each opponent's end step, if you didn't lose life this turn, you may put a quest counter on
//!   Luminarch Ascension."
//! - "{1}{W}: Create a 4/4 white Angel creature token with flying. Activate only if Luminarch Ascension has four or
//!   more quest counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "LuminarchAscension.LuminarchAscensionCondition",
    did_not_lose_life,
)];

fn did_not_lose_life(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).life_lost == 0
}
