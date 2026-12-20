//! Mark of Eviction: "At the beginning of your upkeep, return enchanted creature and all Auras attached to that
//! creature to their owners' hands."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MarkOfEviction.MarkOfEvictionEffect", apply)];

/// Returns the enchanted creature (using LKI if this Aura left the battlefield) and all Auras attached to it to
/// their owners' hands.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let src = game.obj(cx.source_id());
    let Some((enchanted, zcc)) =
        (if src.zone == Zone::Battlefield && src.zcc == cx.source.1 { src.attached_to } else { src.lki_attached_to })
    else {
        return Some(());
    };
    if game.obj(enchanted).zone != Zone::Battlefield || game.obj(enchanted).zcc != zcc {
        return Some(());
    }
    let mut to_hand: Vec<ObjId> = vec![enchanted];
    for att in game.attachments(enchanted).collect::<Vec<_>>() {
        if game.obj(att).zone == Zone::Battlefield && game.has_subtype(att, "Aura") {
            to_hand.push(att);
        }
    }
    for id in to_hand {
        if game.obj(id).zone == Zone::Battlefield {
            game.move_to(id, Zone::Hand);
        }
    }
    Some(())
}
