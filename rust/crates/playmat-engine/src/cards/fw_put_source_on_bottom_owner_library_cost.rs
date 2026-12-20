//! `PutSourceOnBottomOwnerLibraryCost`: put the source permanent (or its battlefield LKI, such as
//! in a dies trigger) on the bottom of its owner's library (Timestream Navigator, The Spot, Living Portal).

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::pay_cost("PutSourceOnBottomOwnerLibraryCost", can_pay, pay)];

fn can_pay(game: &Game, cx: &PayCostCx) -> bool {
    let o = game.obj(cx.source);
    (o.zone == Zone::Battlefield && !o.phased_out)
        || (!matches!(o.zone, Zone::Battlefield | Zone::Library) && o.power_lki.is_some())
}

fn pay(game: &mut Game, _d: &mut dyn Decider, cx: &PayCostCx) -> Option<bool> {
    if !can_pay(game, cx) {
        return Some(false);
    }
    to_library(game, cx.source, false);
    Some(true)
}
