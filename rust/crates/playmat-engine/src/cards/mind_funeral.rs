//! Mind Funeral: "Target opponent reveals cards from the top of their library until four land cards are revealed.
//! That player puts all cards revealed this way into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("MindFuneral.MindFuneralEffect", apply)];

/// Reveals cards from the top of target opponent's library until four land cards are revealed (or the library runs
/// out), then puts all revealed cards into that player's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(opp) = cx.player(0) else { return Some(()) };
    let mut revealed = Vec::new();
    let mut lands = 0usize;
    for &c in &game.player(opp).library {
        revealed.push(c);
        if game.obj(c).is(CardType::Land) {
            lands += 1;
            if lands == 4 {
                break;
            }
        }
    }
    if revealed.is_empty() {
        return Some(());
    }
    let (src, zcc) = cx.source;
    let shown = revealed.iter().copied().map(|c| (c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: shown });
    if !put_cards(game, d, opp, &revealed, crate::card::PutCards::Graveyard) {
        return None;
    }
    Some(())
}
