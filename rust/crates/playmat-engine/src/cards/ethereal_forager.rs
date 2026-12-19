//! Ethereal Forager: "Whenever Ethereal Forager attacks, you may return an instant or sorcery card exiled with Ethereal
//! Forager to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("EtherealForager.EtherealForagerEffect", apply)];

/// Chooses up to one instant or sorcery card delved with this permanent and returns it to its owner's hand.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let delved: Vec<ObjId> = game
        .obj(src)
        .delved_cards
        .iter()
        .copied()
        .filter(|&c| game.obj(c).zone == Zone::Exile)
        .collect();
    let matching: Vec<ObjId> = delved
        .iter()
        .copied()
        .filter(|&c| game.has_type(c, CardType::Instant) || game.has_type(c, CardType::Sorcery))
        .collect();
    if matching.is_empty() {
        return Some(());
    }
    let chosen = choose_cards(game, d, you, &delved, &matching, 0, 1, &item_rule(game, cx.item))?;
    let Some(&card) = chosen.first() else {
        return Some(());
    };
    if game.obj(card).zone == Zone::Exile {
        game.move_to(card, Zone::Hand);
        game.obj_mut(src).delved_cards.retain(|&c| c != card);
    }
    Some(())
}
