//! Dovin Baan: "+1: Until your next turn, up to one target creature gets -3/-0 and its activated abilities can't be
//! activated. -1: You gain 2 life and draw a card. -7: You get an emblem with 'Your opponents can't untap more than
//! two permanents during their untap steps.'"

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::rule(
    "DovinBaan.DovinBaanCantActivateAbilitiesEffect",
    Rule::CantUseActivatedAbilities(the_target),
)
.until_your_next_turn()];

fn the_target(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.target_obj(game, 0) == Some(id)
}
