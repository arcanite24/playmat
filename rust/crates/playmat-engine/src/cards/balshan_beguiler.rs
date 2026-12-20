//! Balshan Beguiler: "Whenever Balshan Beguiler deals combat damage to a player, that player reveals the top two
//! cards of their library. You choose one of those cards and put it into their graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("BalshanBeguiler.BalshanBeguilerEffect", apply)];

/// Reveal the top two cards of the damaged player's library; the controller chooses one to put into its owner's
/// graveyard.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let you = cx.controller();
    let top: Vec<ObjId> = game.player(player).library.iter().take(2).copied().collect();
    if top.is_empty() {
        return Some(());
    }
    let zcc = game.obj(cx.source_id()).zcc;
    let shown = top.iter().map(|c| (*c, Zone::Library)).collect();
    game.revealed.push(crate::state::Revealed { source: cx.source_id(), zcc, paren: false, cards: shown });
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, you, &top, &top, 1, 1, &rule)?;
    for c in chosen {
        if game.obj(c).zone == Zone::Library {
            game.move_to(c, Zone::Graveyard);
        }
    }
    Some(())
}
