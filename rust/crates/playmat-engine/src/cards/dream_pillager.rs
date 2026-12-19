//! Dream Pillager: "Flying. Whenever Dream Pillager deals combat damage to a player, exile that many cards from the
//! top of your library. Until end of turn, you may cast nonland cards from among those exiled cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DreamPillager.DreamPillagerEffect", apply)];

/// Exiles the top X cards of your library (X = combat damage dealt); until end of turn, you may cast nonland cards
/// from among them.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let amount = cx.item.x;
    if amount <= 0 {
        return Some(());
    }
    let cards: Vec<ObjId> = game.player(you).library.iter().take(amount as usize).copied().collect();
    if cards.is_empty() {
        return Some(());
    }
    let turn = game.turn;
    for c in cards {
        game.move_to(c, Zone::Exile);
        if game.obj(c).zone == Zone::Exile && !game.has_type(c, CardType::Land) {
            let o = game.obj_mut(c);
            o.may_play = Some((you, turn));
            o.may_play_end_step = false;
            o.may_play_while = None;
            o.cast_only = true;
        }
    }
    Some(())
}
