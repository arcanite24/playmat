//! `ExileTopCardOfGraveyardCost`: exile the top card of your graveyard.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("ExileTopCardOfGraveyardCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    !game.player(cx.seat).graveyard.is_empty()
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    let Some(top) = game.player(cx.seat).graveyard.last().copied() else {
        return Some(false);
    };
    game.move_to(top, Zone::Exile);
    Some(true)
}
