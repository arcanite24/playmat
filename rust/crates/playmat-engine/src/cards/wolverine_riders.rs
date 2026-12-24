//! Wolverine Riders: "At the beginning of each upkeep, create a 1/1 green Elf Warrior creature token. Whenever
//! another Elf you control enters, you gain life equal to its toughness."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("WolverineRiders.WolverineRidersValue", entering_toughness)];

/// Returns the toughness of the entering creature recorded on the resolving trigger.
fn entering_toughness(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    let Some(entering) = game.resolving_item.as_ref().and_then(|i| i.entering) else {
        return 0;
    };
    game.power_toughness(entering).1
}
