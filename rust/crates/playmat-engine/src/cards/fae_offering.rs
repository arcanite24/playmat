//! Fae Offering: "At the beginning of each end step, if you've cast both a creature spell and a noncreature spell this
//! turn, create a Clue token, a Food token, and a Treasure token."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("FaeOffering.FaeOfferingCondition", cast_both)];

fn cast_both(game: &Game, you: Seat, _source: ObjId) -> bool {
    let mut saw_creature = false;
    let mut saw_noncreature = false;
    for seen in &game.watch.spells {
        if seen.caster == you {
            if seen.creature {
                saw_creature = true;
            } else {
                saw_noncreature = true;
            }
            if saw_creature && saw_noncreature {
                return true;
            }
        }
    }
    false
}
