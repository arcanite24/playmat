//! Sindbad: "{T}: Draw a card and reveal it. If it isn't a land card, discard it."

use super::*;
use crate::state::Revealed;

pub const HANDLERS: &[Handler] = &[Handler::effect("Sindbad.SindbadEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let top = game.player(you).library.first().copied();
    let before = game.player(you).drawn;
    draw(game, you, 1);
    if game.player(you).drawn != before + 1 {
        return Some(());
    }
    let Some(card) = top else { return Some(()) };
    game.revealed.push(Revealed {
        source: cx.source_id(),
        zcc: cx.source.1,
        paren: false,
        cards: vec![(card, Zone::Hand)],
    });
    if !game.has_type(card, CardType::Land) && game.obj(card).zone == Zone::Hand {
        discard_card(game, you, card);
        game.discarded_cards();
    }
    Some(())
}
