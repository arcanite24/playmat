//! Altar of the Lost: "Altar of the Lost enters tapped. {T}: Add two mana in any combination of colors. Spend this
//! mana only to cast spells with flashback from a graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::spend("AltarOfTheLost.AltarOfTheLostManaBuilder", spend)];

/// Allows spending this mana only to cast a spell with flashback from a graveyard.
fn spend(game: &Game, cx: &SpendCx) -> bool {
    if !cx.spell() {
        return false;
    }
    let o = game.obj(cx.on);
    let from_gy = o.zone == Zone::Graveyard || o.cast_from == Some(Zone::Graveyard);
    if !from_gy {
        return false;
    }
    o.def
        .abilities
        .iter()
        .any(|a| matches!(a, AbilityDef::FlashbackAbility { .. }))
        || o.flashback_turn == Some(game.turn)
}
