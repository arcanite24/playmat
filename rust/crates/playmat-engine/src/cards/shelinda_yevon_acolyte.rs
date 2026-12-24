//! Shelinda, Yevon Acolyte: "Lifelink. Whenever another creature you control enters, put a +1/+1 counter on that
//! creature if its power is less than Shelinda's power. Otherwise, put a +1/+1 counter on Shelinda."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("ShelindaYevonAcolyte.ShelindaYevonAcolyteCondition", less_power)];

/// Checks whether the entering creature's power is strictly less than Shelinda's power (using LKI if Shelinda left).
fn less_power(game: &Game, _you: Seat, source: ObjId) -> bool {
    let Some(entering) = game.resolving_item.as_ref().and_then(|i| i.entering) else {
        return false;
    };
    let entering_power = if game.obj(entering).zone == Zone::Battlefield {
        game.power_toughness(entering).0
    } else {
        game.obj(entering).power_lki.unwrap_or(game.obj(entering).def.power)
    };
    let source_power = if game.obj(source).zone == Zone::Battlefield {
        game.power_toughness(source).0
    } else {
        game.obj(source).power_lki.unwrap_or(game.obj(source).def.power)
    };
    entering_power < source_power
}
