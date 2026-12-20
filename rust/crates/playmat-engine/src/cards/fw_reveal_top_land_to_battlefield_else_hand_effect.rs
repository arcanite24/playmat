//! `RevealTopLandToBattlefieldElseHandEffect([cardTextOtherwise])`: "Reveal the top card of your library. If it's a
//! land card, put it onto the battlefield. Otherwise, put it into your hand." (Coiling Oracle, Nadu, Winged Wisdom,
//! Skyward Eye Prophets).

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::effect("RevealTopLandToBattlefieldElseHandEffect", apply).args(&["text"]),
];

fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else {
        return Some(());
    };
    let zcc = game.obj(cx.source_id()).zcc;
    game.revealed.push(crate::state::Revealed {
        source: cx.source_id(),
        zcc,
        paren: false,
        cards: vec![(card, Zone::Library)],
    });
    if game.has_type(card, CardType::Land) {
        if !put_cards(game, d, you, &[card], crate::card::PutCards::Battlefield) {
            return None;
        }
    } else {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
