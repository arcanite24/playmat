//! Advanced Reconstruction: "At the beginning of your first main phase, mill a card, then exile a card from your
//! graveyard at random. You may play the exiled card this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("AdvancedReconstruction.AdvancedReconstructionEffect", apply)];

/// Exiles a random card from the controller's graveyard and allows them to play it this turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let controller = cx.controller();
    let gy = game.player(controller).graveyard.clone();
    if gy.is_empty() {
        return Some(());
    }
    let i = if gy.len() < 2 { 0 } else { game.rng.next_int_bound(gy.len() as i32) as usize };
    let card = gy[i];
    game.move_to(card, Zone::Exile);
    if game.obj(card).zone == Zone::Exile {
        let turn = game.turn;
        let o = game.obj_mut(card);
        o.may_play = Some((controller, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.any_mana = false;
        o.cast_only = false;
    }
    Some(())
}
