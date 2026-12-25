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
    let exiled: Vec<ObjId> = game
        .exile
        .iter()
        .copied()
        .filter(|&id| game.obj(id).exiled_with == Some(cx.source))
        .collect();
    if exiled.is_empty() {
        return Some(());
    }
    let max = (result as usize).min(exiled.len());
    let chosen = choose_cards(game, d, you, &exiled, &exiled, 0, max, "to return to hand")?;
    for card in chosen {
        if game.obj(card).zone == Zone::Exile {
            game.move_to(card, Zone::Hand);
        }
    }
    Some(())
}
