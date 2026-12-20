//! Invasion of Pyrulea // Gargantuan Slabhorn: "When Invasion of Pyrulea enters, scry 3, then reveal the top card
//! of your library. If it's a land or double-faced card, draw a card."
//! (`TransformedPredicate` is handled in `transformed_predicate.rs`.)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("InvasionOfPyrulea.InvasionOfPyruleaEffect", apply)];

/// Scry 3, then reveal the top card of your library. If that card is a land or double-faced card, draw a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let rule = item_rule(game, cx.item);
    if !scry(game, d, you, 3, &rule) {
        return None;
    }
    let Some(&card) = game.player(you).library.first() else {
        return Some(());
    };
    let src = cx.source_id();
    game.revealed.push(crate::state::Revealed {
        source: src,
        zcc: game.obj(src).zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    let def = &game.obj(card).def;
    if def.is(CardType::Land) || def.back.is_some() || def.transform_back.is_some() {
        cx.run(game, d, &[EffectDef::DrawCardSourceControllerEffect { amount: crate::card::Amount::Fixed(1) }]);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
