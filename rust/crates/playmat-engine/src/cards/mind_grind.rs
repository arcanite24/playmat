//! Mind Grind: "Each opponent reveals cards from the top of their library until they reveal X land cards, then puts
//! all cards revealed this way into their graveyard. X can't be 0."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindGrind.MindGrindEffect", apply)];

/// For each opponent in turn order, reveals cards from the top of their library until X land cards are revealed
/// (or the library runs out), then moves all revealed cards to that player's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let x = cx.item.x;
    if x < 1 {
        return Some(());
    }
    let you = cx.controller();
    let zcc = cx.source.1;
    for i in 1..game.seats() {
        let opp = (you + i) % game.seats();
        if game.player(opp).lost {
            continue;
        }
        let mut lands = 0;
        let mut cards = Vec::new();
        for c in game.player(opp).library.clone() {
            cards.push(c);
            if game.obj(c).is(CardType::Land) {
                lands += 1;
                if lands == x {
                    break;
                }
            }
        }
        if !cards.is_empty() {
            let shown = cards.iter().map(|c| (*c, Zone::Library)).collect();
            game.revealed.push(crate::state::Revealed {
                source: cx.source_id(),
                zcc,
                paren: false,
                cards: shown,
            });
        }
        for c in cards {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
