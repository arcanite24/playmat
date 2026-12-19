//! Lobelia, Defender of Bag End: "When Lobelia enters, look at the top card of each opponent's library and exile those
//! cards face down."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("LobeliaDefenderOfBagEnd.LobeliaDefenderOfBagEndETBEffect", apply)];

/// Looks at the top card of each opponent's library and exiles those cards face down in this permanent's exile zone.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    if !cx.source_on_battlefield(game) {
        return Some(());
    }
    let you = cx.controller();
    let src = cx.source_id();
    let src_zcc = cx.source.1;
    let mut top_cards = Vec::new();
    for opp in game.opponents_of(you) {
        if let Some(&card) = game.player(opp).library.first() {
            top_cards.push(card);
        }
    }
    if !top_cards.is_empty() {
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: src,
            zcc: src_zcc,
            bare: false,
            cards: top_cards.clone(),
        });
    }
    for card in top_cards {
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone == Zone::Exile {
            game.exiled_for_source.push((src, src_zcc, card));
            let o = game.obj_mut(card);
            o.face_down = true;
            o.exiled_face_down = true;
            o.exiled_with = Some((src, src_zcc));
        }
    }
    Some(())
}
