//! Shrine of Piercing Vision: "At the beginning of your upkeep or whenever you cast a blue spell, put a charge
//! counter on Shrine of Piercing Vision. {T}, Sacrifice Shrine of Piercing Vision: Look at the top X cards of your
//! library, where X is the number of charge counters on Shrine of Piercing Vision. Put one of those cards into your
//! hand and the rest on the bottom of your library in any order."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::effect("ShrineOfPiercingVision.ShrineOfPiercingVisionEffect", apply)];

/// Looks at the top X cards of your library (X = charge counters on Shrine of Piercing Vision as it last existed on
/// the battlefield), puts one into your hand, and puts the rest on the bottom of your library in any order.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = game.obj(cx.source_id());
    let counters = if src.zone == Zone::Battlefield { &src.counters } else { &src.lki_counters };
    let x = counters.iter().filter(|(n, _)| n == "charge").map(|(_, k)| *k).sum::<i32>();
    if x <= 0 {
        return Some(());
    }
    let mut cards: Vec<ObjId> = game.player(you).library.iter().take(x as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    game.looked_at.push(crate::state::LookedAt {
        viewer: you,
        source: cx.source_id(),
        zcc,
        bare: true,
        cards: cards.clone(),
    });
    let picked = choose_cards(game, d, you, &cards, &cards, 1, 1, "card to put into your hand")?;
    if let Some(&card) = picked.first() {
        cards.retain(|&c| c != card);
        game.move_to(card, Zone::Hand);
    }
    if !put_on_library(game, d, you, &cards, false, true) {
        return None;
    }
    Some(())
}
