//! Sam, Loyal Attendant: "Partner with Frodo, Adventurous Hobbit. At the beginning of combat on your turn, create a
//! Food token. Activated abilities of Foods you control cost {1} less to activate."

use super::*;
use crate::card::ManaCost;

pub const HANDLERS: &[Handler] =
    &[Handler::cost("SamLoyalAttendant.SamLoyalAttendantEffect", CostKind::Reduce, food_you_control, one_less)];

fn food_you_control(game: &Game, cx: &StaticCx, of: &CostCx) -> bool {
    of.ability.is_some()
        && game.obj(of.card).zone == Zone::Battlefield
        && game.obj(of.card).controller == cx.controller
        && game.has_subtype(of.card, "Food")
}

fn one_less(_: &Game, _: &StaticCx, _: &CostCx, cost: &mut ManaCost) {
    cost.generic = cost.generic.saturating_sub(1);
}
