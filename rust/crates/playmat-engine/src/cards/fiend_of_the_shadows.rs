//! Fiend of the Shadows: "Whenever Fiend of the Shadows deals combat damage to a player, that player exiles a card
//! from their hand. You may play that card for as long as it remains exiled."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("FiendOfTheShadows.FiendOfTheShadowsEffect", apply)];

/// Has the damaged player choose a card from their hand to exile, then makes it playable by the controller for as long
/// as it remains exiled.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let hand = game.player(player).hand.clone();
    if hand.is_empty() {
        return Some(());
    }
    let rule = item_rule(game, cx.item);
    let chosen = choose_cards(game, d, player, &hand, &hand, 1, 1, &rule)?;
    let Some(&card) = chosen.first() else { return Some(()) };
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let o = game.obj_mut(card);
        o.may_play = Some((cx.controller(), u32::MAX));
        o.may_play_end_step = false;
        o.may_play_while = None;
    }
    Some(())
}
