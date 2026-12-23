//! Shadowfax, Lord of Horses: "Whenever Shadowfax, Lord of Horses attacks, you may put a creature card with lesser
//! power from your hand onto the battlefield tapped and attacking."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("ShadowfaxLordOfHorses.ShadowfaxLordOfHorsesPredicate", matches)];

fn matches(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else {
        return false;
    };
    game.power_toughness(id).0 < game.power_toughness(src).0
}
