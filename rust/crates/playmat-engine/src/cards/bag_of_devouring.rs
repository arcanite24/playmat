//! Bag of Devouring: "Whenever you sacrifice another nontoken artifact or creature, exile it.
//! {2}, {T}, Sacrifice another artifact or creature: Draw a card.
//! {3}, {T}, Sacrifice Bag of Devouring: Roll a d10. Return up to X cards from among cards exiled with Bag of
//! Devouring to their owners' hands, where X is the result."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BagOfDevouring.BagOfDevouringEffect", apply)];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let result = roll_die(game, you, 10, cx.source_id());
    if result <= 0 {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let bf_zcc = if cx.source_on_battlefield(game) { zcc } else { zcc.saturating_sub(1) };
    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&id| {
            game.obj(id).exiled_with.is_some_and(|(s, z)| s == src && (z == bf_zcc || z == zcc))
                || game.exiled_for_source.iter().any(|&(s, z, c)| c == id && s == src && (z == bf_zcc || z == zcc))
        })
        .collect();
    let chosen = choose_cards(game, d, you, &exiled, &exiled, 0, result as usize, "to return to hand")?;
    for card in chosen {
        if game.obj(card).zone == Zone::Exile {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
