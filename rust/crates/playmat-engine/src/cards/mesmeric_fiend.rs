//! Mesmeric Fiend: "When Mesmeric Fiend enters, target opponent reveals their hand and you choose a nonland card from
//! it. Exile that card. When Mesmeric Fiend leaves the battlefield, return the exiled card to its owner's hand."

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("MesmericFiend.MesmericFiendExileEffect", apply)
        .filters(&["StaticFilters.FILTER_CARD_NON_LAND"]),
    Handler::effect("MesmericFiend.MesmericFiendLeaveEffect", return_exiled),
];

/// Reveals target opponent's hand, lets you choose a nonland card from it, and exiles that card linked to this
/// permanent's exile zone (so the leaves-the-battlefield trigger returns it to its owner's hand).
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    let (src, zcc) = cx.source;
    let hand = game.player(opp).hand.clone();
    if !hand.is_empty() {
        let cur_zcc = game.obj(src).zcc;
        let cards = hand.iter().map(|&c| (c, Zone::Hand)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc: cur_zcc, paren: false, cards });
    }
    let possible: Vec<ObjId> =
        hand.iter().copied().filter(|&c| game.filter_matches(&cx.filters[0], you, Some(src), c)).collect();
    if possible.is_empty() {
        return Some(());
    }
    let Some(&card) = choose_cards(game, d, you, &hand, &possible, 1, 1, "nonland card to exile")?.first() else {
        return Some(());
    };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.exiled_with = Some((src, zcc));
        o.exiled_face_down = false;
        o.face_down = false;
        game.exiled_for_source.push((src, zcc, card));
    }
    Some(())
}

/// Returns the card exiled with this permanent to its owner's hand.
fn return_exiled(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let (src, zcc) = cx.source;
    let prev = zcc.saturating_sub(1);
    let cards: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&c| {
            let ew = game.obj(c).exiled_with;
            ew == Some((src, zcc)) || ew == Some((src, prev))
        })
        .collect();
    for card in cards {
        if game.obj(card).zone == Zone::Exile {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
