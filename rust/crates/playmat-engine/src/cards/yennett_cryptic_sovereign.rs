//! Yennett, Cryptic Sovereign: "Flying, vigilance, menace. Whenever Yennett, Cryptic Sovereign attacks, reveal the
//! top card of your library. You may cast it without paying its mana cost if its mana value is odd. If you don't
//! cast it, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("YennettCrypticSovereign.YennettCrypticSovereignEffect", apply)];

/// Reveals the top card of your library; if its mana value is odd, offers to cast it for free. Otherwise (or if
/// you decline to cast it), draws a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(card) = game.player(you).library.first().copied() else { return Some(()) };
    let source = cx.source_id();
    let zcc = game.obj(source).zcc;
    game.revealed.push(crate::state::Revealed { source, zcc, paren: false, cards: vec![(card, Zone::Library)] });
    let mv = game.obj(card).def.mana_value();
    if mv % 2 == 1 {
        let message = format!("Cast {} without paying its mana cost?", log::object(game, card));
        if choose_use(game, d, you, &message)? {
            cast_free(game, d, you, card);
            if d.stopped() {
                return None;
            }
            return Some(());
        }
    }
    dredge_or_draw(game, d, you, 1);
    if d.stopped() {
        return None;
    }
    Some(())
}
