//! Gunner Conscript: "When Gunner Conscript dies, if it was enchanted, create a Junk token. When Gunner Conscript
//! dies, if it was equipped, create a Junk token."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::condition("GunnerConscript.GunnerConscriptEnchantedCondition", was_enchanted),
    Handler::condition("GunnerConscript.GunnerConscriptEquippedCondition", was_equipped),
];

fn has_attachment(game: &Game, source: ObjId, want_equipment: bool) -> bool {
    let o = game.obj(source);
    let attachments = if o.zone == Zone::Battlefield {
        game.battlefield
            .iter()
            .copied()
            .filter(|&id| game.attached(id) == Some(source))
            .collect::<Vec<_>>()
    } else {
        o.lki_attachments.iter().map(|&(id, _)| id).collect::<Vec<_>>()
    };
    attachments.into_iter().any(|id| {
        let ao = game.obj(id);
        let is_match = |def: &CardDef| {
            if want_equipment {
                def.subtypes.iter().any(|s| s.eq_ignore_ascii_case("Equipment"))
            } else {
                def.is(CardType::Enchantment)
            }
        };
        if ao.zone == Zone::Battlefield {
            if want_equipment {
                game.has_subtype(id, "Equipment")
            } else {
                game.has_type(id, CardType::Enchantment)
            }
        } else if let Some(def) = &ao.lki_def {
            is_match(def)
        } else {
            is_match(&ao.def)
        }
    })
}

fn was_enchanted(game: &Game, _you: Seat, source: ObjId) -> bool {
    has_attachment(game, source, false)
}

fn was_equipped(game: &Game, _you: Seat, source: ObjId) -> bool {
    has_attachment(game, source, true)
}
