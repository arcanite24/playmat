//! Codsworth, Handy Helper: "{T}: Add {W}{W}. Spend this mana only to cast Aura and/or Equipment spells."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::spend("CodsworthHandyHelper.CodsworthHandyHelperManaBuilder", spend)];

fn spend(game: &Game, cx: &SpendCx) -> bool {
    cx.spell() && (game.has_subtype(cx.on, "Aura") || game.has_subtype(cx.on, "Equipment"))
}
