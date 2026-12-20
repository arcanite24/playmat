//! Undercity Informer: "{1}, Sacrifice a creature: Target player reveals cards from the top of their library until
//! they reveal a land card, then puts those cards into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("UndercityInformer.UndercityInformerEffect", apply)];

/// Reveals cards from the top of the target player's library until a land card is revealed, then puts all revealed
/// cards into that player's graveyard.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let library: Vec<ObjId> = game.player(player).library.clone();
    let mut revealed: Vec<(ObjId, Zone)> = Vec::new();
    let mut to_graveyard: Vec<ObjId> = Vec::new();
    for card in library {
        revealed.push((card, Zone::Library));
        to_graveyard.push(card);
        if game.has_type(card, CardType::Land) {
            break;
        }
    }
    if !revealed.is_empty() {
        let src = cx.source_id();
        let zcc = game.obj(src).zcc;
        game.revealed.push(crate::state::Revealed { source: src, zcc, paren: false, cards: revealed });
    }
    for card in to_graveyard {
        game.move_to(card, Zone::Graveyard);
    }
    Some(())
}
