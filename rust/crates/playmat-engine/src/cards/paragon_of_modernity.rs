//! Paragon of Modernity: "Flying. {3}: Paragon of Modernity gets +1/+1 until end of turn. If exactly three colors of
//! mana were spent to activate this ability, put a +1/+1 counter on it instead."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "ParagonOfModernity.ParagonOfModernityCondition",
    three_colors_spent,
)];

fn three_colors_spent(game: &Game, _you: Seat, source: ObjId) -> bool {
    game.obj(source).spent_colors.iter().filter(|n| **n > 0).count() == 3
}
