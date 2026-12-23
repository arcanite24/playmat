//! Mask of Intolerance: "At the beginning of each player's upkeep, if there are four or more basic land types among
//! lands that player controls, Mask of Intolerance deals 3 damage to that player."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("MaskOfIntolerance.MaskOfIntoleranceCondition", active_domain_four)];

fn active_domain_four(game: &Game, _you: Seat, _source: ObjId) -> bool {
    let Some(active) = game.active else {
        return false;
    };
    let basics = ["Plains", "Island", "Swamp", "Mountain", "Forest"];
    let mut seen = [false; 5];
    for &id in game.battlefield.iter() {
        if game.obj(id).controller == active && game.has_type(id, CardType::Land) {
            for (i, b) in basics.iter().enumerate() {
                if !seen[i] && game.has_subtype(id, b) {
                    seen[i] = true;
                }
            }
        }
    }
    seen.iter().filter(|&&b| b).count() >= 4
}
