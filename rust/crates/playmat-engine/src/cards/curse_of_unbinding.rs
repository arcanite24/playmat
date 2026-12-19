//! Curse of Unbinding: "At the beginning of enchanted player's upkeep, that player reveals cards from the top of
//! their library until they reveal a creature card. Put that card onto the battlefield under your control. That player
//! puts the rest of the revealed cards into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("CurseOfUnbinding.CurseOfUnbindingEffect", apply)];

/// Reveals cards from the top of the active/enchanted player's library until a creature card is revealed, puts that
/// creature onto the battlefield under the Aura controller's control, and puts the rest into that player's graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0).or(game.active) else { return Some(()) };
    let you = cx.controller();
    let library = game.player(player).library.clone();
    let mut revealed = Vec::new();
    let mut creature = None;
    for c in library {
        revealed.push(c);
        if game.obj(c).is(CardType::Creature) {
            creature = Some(c);
            break;
        }
    }
    if !revealed.is_empty() {
        let zcc = game.obj(cx.source_id()).zcc;
        let cards = revealed.iter().map(|&c| (c, Zone::Library)).collect();
        game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards });
    }
    if let Some(c) = creature {
        if !put_cards(game, d, you, &[c], crate::card::PutCards::Battlefield) {
            return None;
        }
    }
    for c in revealed {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
