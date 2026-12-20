//! Balustrade Spy: "Flying. When Balustrade Spy enters the battlefield, target player reveals cards from the top of
//! their library until they reveal a land card, then puts those cards into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalustradeSpy.BalustradeSpyEffect", apply)];

/// Target player reveals from the top of their library until a land card, then puts all revealed cards into their
/// graveyard
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(p) = cx.player(0) else { return Some(()) };
    let mut cards = Vec::new();
    for c in game.player(p).library.clone() {
        cards.push(c);
        if game.obj(c).is(CardType::Land) {
            break;
        }
    }
    if !cards.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    }
    for c in cards {
        game.move_to(c, Zone::Graveyard);
    }
    Some(())
}
