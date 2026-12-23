//! Great Hall of the Citadel: "{1}, {T}: Add two mana in any combination of colors. Spend this mana only to cast
//! legendary spells."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("GreatHallOfTheCitadel.GreatHallOfTheCitadelManaBuilder", spend_legendary)];

fn spend_legendary(game: &Game, cx: &SpendCx) -> bool {
    cx.spell() && game.has_supertype(cx.on, "LEGENDARY")
}
