//! Intermediate Chirography: "At the beginning of each end step, if a modified creature died under your control this
//! turn, create a 2/1 white and black Inkling creature token with flying."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "IntermediateChirography.IntermediateChirographyCondition",
    modified_creature_died,
)];

fn modified_creature_died(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.left_battlefield.iter().any(|l| {
        if !l.died || !l.creature || l.controller != you {
            return false;
        }
        if l.counters.iter().any(|(_, n)| *n > 0) {
            return true;
        }
        game.obj(l.id).lki_attachments.iter().any(|&(att, zcc)| {
            let o = game.obj(att);
            let is_equip = if o.zone == Zone::Battlefield && o.zcc == zcc {
                game.has_subtype(att, "Equipment")
            } else {
                o.lki_def
                    .as_ref()
                    .unwrap_or(&o.def)
                    .subtypes
                    .iter()
                    .any(|s| s == "Equipment")
            };
            if is_equip {
                return true;
            }
            let is_aura = if o.zone == Zone::Battlefield && o.zcc == zcc {
                game.has_subtype(att, "Aura")
            } else {
                o.lki_def
                    .as_ref()
                    .unwrap_or(&o.def)
                    .subtypes
                    .iter()
                    .any(|s| s == "Aura")
            };
            is_aura && o.controller == you
        })
    })
}
