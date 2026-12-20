//! Candles of Leng: "{4}, {T}: Reveal the top card of your library. If it has the same name as a card in your
//! graveyard, put it into your graveyard. Otherwise, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CandlesOfLeng.CandlesOfLengEffect", apply)];

/// Reveals the top card of the controller's library. Moves it to the graveyard if a card in their graveyard shares
/// its name; otherwise moves it directly to their hand (matching XMage Java's `moveCards(card, Zone.HAND, ...)`).
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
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
    let card_name = game.obj(card).def.name.clone();
    let has_same_name = !card_name.is_empty()
        && game.player(you).graveyard.iter().any(|g| game.obj(*g).def.name == card_name);
    if has_same_name {
        game.move_to(card, Zone::Graveyard);
    } else {
        game.move_to(card, Zone::Hand);
    }
    Some(())
}
