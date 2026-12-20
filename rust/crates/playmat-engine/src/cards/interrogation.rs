//! Interrogation: "Target player discards a card. Then that player discards another card unless they pay 3 life."

use super::*;
use crate::card::CostDef;

pub const HANDLERS: &[Handler] = &[Handler::effect("Interrogation.InterrogationEffect", apply)];

/// Offers the target player the choice to pay 3 life; if they cannot, decline, or fail to pay, they discard a card.
fn apply(game: &mut Game, d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(player) = cx.player(0) else { return Some(()) };
    let cost = CostDef::PayLifeCost { amount: 3 };
    let paid = if can_pay_cost(game, player, cx.source_id(), &cost)
        && choose_use(game, d, player, "Pay 3 life to avoid discarding a card?")?
    {
        pay_cost(game, d, player, cx.source_id(), &cost)
    } else {
        false
    };
    if d.stopped() {
        return None;
    }
    if !paid {
        discard(game, d, player, 1);
        if d.stopped() {
            return None;
        }
    }
    Some(())
}
