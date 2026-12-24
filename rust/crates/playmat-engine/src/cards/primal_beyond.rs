//! Primal Beyond: "{T}: Add one mana of any color. Spend this mana only to cast an Elemental spell or activate an
//! ability of an Elemental."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("PrimalBeyond.PrimalBeyondManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    game.has_subtype(cx.on, "Elemental")
}
