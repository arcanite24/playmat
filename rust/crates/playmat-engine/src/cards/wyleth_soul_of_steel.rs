//! Wyleth, Soul of Steel: "Trample. Whenever Wyleth, Soul of Steel attacks, draw a card for each Aura and Equipment
//! attached to it."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::value("WylethSoulOfSteel.WylethSoulOfSteelValue", attached_auras_and_equipment)];

/// Counts Auras and Equipment attached to Wyleth (or in its `lki_attachments` if it left the battlefield).
fn attached_auras_and_equipment(game: &Game, _you: Seat, source: ObjId, _x: i32) -> i32 {
    let is_aura_or_equip = |id: ObjId| game.has_subtype(id, "Aura") || game.has_subtype(id, "Equipment");
    let o = game.obj(source);
    if o.zone == Zone::Battlefield {
        game.battlefield
            .iter()
            .filter(|&&id| game.attached(id) == Some(source) && is_aura_or_equip(id))
            .count() as i32
    } else {
        o.lki_attachments
            .iter()
            .filter(|&&(id, _)| is_aura_or_equip(id))
            .count() as i32
    }
}
