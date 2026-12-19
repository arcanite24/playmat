//! Petals of Insight: "Look at the top three cards of your library. You may put those cards on the bottom of your
//! library in any order. If you do, return Petals of Insight to its owner's hand. Otherwise, draw three cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("PetalsOfInsight.PetalsOfInsightEffect", apply)];

/// Looks at the top three cards of the controller's library. Optionally puts them on the bottom in any order and
/// returns this spell from the stack to its owner's hand; otherwise draws three cards.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let src = cx.source_id();
    let cards: Vec<ObjId> = game.player(you).library.iter().copied().take(3).collect();
    if !cards.is_empty() {
        let zcc = game.obj(src).zcc;
        game.looked_at.push(crate::state::LookedAt {
            viewer: you,
            source: src,
            zcc,
            bare: false,
            cards: cards.clone(),
        });
    }
    if choose_use(game, d, you, "Put the cards on the bottom of your library in any order?")? {
        if !put_on_library(game, d, you, &cards, false, true) {
            return None;
        }
        if game.obj(src).zone == Zone::Stack {
            game.move_to(src, Zone::Hand);
        }
    } else {
        draw(game, you, 3);
    }
    Some(())
}
