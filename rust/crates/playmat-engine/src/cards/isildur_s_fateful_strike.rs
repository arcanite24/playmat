//! Isildur's Fateful Strike: "Destroy target creature. If its controller has more than four cards in hand, they exile
//! cards from their hand equal to the difference."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("IsildursFatefulStrike.IsildursFatefulStrikeEffect", apply)];

/// Destroys the targeted creature, then if its controller has more than four cards in hand, they exile cards from
/// their hand equal to the difference.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(perm) = cx.obj(0) else { return Some(()) };
    if game.obj(perm).zone != Zone::Battlefield {
        return Some(());
    }
    let ctrl = game.obj(perm).controller;
    destroy(game, perm);
    let hand = game.player(ctrl).hand.clone();
    if hand.len() <= 4 {
        return Some(());
    }
    let diff = hand.len() - 4;
    let chosen = choose_cards(game, d, ctrl, &hand, &hand, diff, diff, &item_rule(game, cx.item))?;
    for c in chosen {
        game.move_to(c, Zone::Exile);
    }
    Some(())
}
