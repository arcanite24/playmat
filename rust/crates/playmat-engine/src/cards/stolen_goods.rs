//! Stolen Goods: "Target opponent exiles cards from the top of their library until they exile a nonland card. Until
//! end of turn, you may cast that card without paying its mana cost."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("StolenGoods.StolenGoodsEffect", apply)];

/// Exiles cards from the top of target opponent's library until a nonland card is exiled, then allows the controller
/// to cast that nonland card without paying its mana cost until end of turn.
fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let you = cx.controller();
    let Some(opp) = cx.player(0) else { return Some(()) };
    if game.player(opp).lost {
        return Some(());
    }
    let turn = game.turn;
    while let Some(card) = game.player(opp).library.first().copied() {
        let is_land = game.obj(card).def.types.contains(&CardType::Land);
        game.move_to(card, Zone::Exile);
        if game.obj(card).zone != Zone::Exile {
            break;
        }
        if is_land {
            continue;
        }
        let o = game.obj_mut(card);
        o.may_play = Some((you, turn));
        o.may_play_end_step = false;
        o.may_play_while = None;
        o.play_free = true;
        o.cast_only = true;
        break;
    }
    Some(())
}
