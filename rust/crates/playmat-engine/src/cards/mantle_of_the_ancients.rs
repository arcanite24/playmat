//! Mantle of the Ancients: "When Mantle of the Ancients enters, return any number of target Aura and/or Equipment
//! cards from your graveyard to the battlefield attached to enchanted creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MantleOfTheAncients.MantleOfTheAncientsEffect", apply)];

/// Returns legal Aura and/or Equipment cards from the graveyard to the battlefield attached to the enchanted
/// creature, skipping any that the creature cannot be attached by (protection).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = game.obj(cx.source_id());
    let Some((perm, perm_zcc)) =
        (if src.zone == Zone::Battlefield && src.zcc == cx.source.1 { src.attached_to } else { src.lki_attached_to })
    else {
        return Some(());
    };
    if game.obj(perm).zone != Zone::Battlefield || game.obj(perm).zcc != perm_zcc {
        return Some(());
    }
    let cards: Vec<ObjId> = cx
        .objs(0)
        .into_iter()
        .filter(|&c| game.obj(c).zone == Zone::Graveyard && !game.protected_from(perm, c))
        .collect();
    if cards.is_empty() {
        return Some(());
    }
    for card in cards {
        if game.obj(card).zone != Zone::Graveyard {
            continue;
        }
        game.attach_entering = Some((card, perm, perm_zcc));
        enter_battlefield(game, d, card, you, false);
        if game.attach_entering.is_some_and(|(a, _, _)| a == card) {
            game.attach_entering = None;
        }
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
