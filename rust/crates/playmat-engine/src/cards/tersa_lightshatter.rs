//! Tersa Lightshatter: "Haste. When Tersa Lightshatter enters, discard up to two cards, then draw that many cards.
//! Whenever Tersa Lightshatter attacks, if there are seven or more cards in your graveyard, exile a card at random
//! from your graveyard. You may play that card this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("TersaLightshatter.TersaLightshatterEffect", apply)];

/// Exiles a random card from the controller's graveyard and allows playing it until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let gy = game.player(you).graveyard.clone();
    if gy.is_empty() {
        return Some(());
    }
    let idx = if gy.len() < 2 { 0 } else { game.rng.next_int_bound(gy.len() as i32) as usize };
    let card = gy[idx];
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.may_play_if = None;
    }
    Some(())
}
