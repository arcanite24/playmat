//! Myr Reservoir: "{T}: Add {C}{C}. Spend this mana only to cast Myr spells or activate abilities of Myr."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("MyrReservoir.MyrReservoirManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    game.has_subtype(cx.on, "Myr")
}
