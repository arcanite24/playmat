//! Dingus Staff: "Whenever a creature dies, Dingus Staff deals 2 damage to that creature's controller."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::effect("DingusStaff.DingusStaffEffect", apply)];

fn apply(game: &mut Game, _d: &mut dyn Decider, cx: &EffectCx) -> Option<()> {
    let Some(died) = cx.obj(0) else { return Some(()) };
    let seat = game.obj(died).controller;
    deal_damage(game, cx.source_id(), Target::Player(seat), 2, false);
    Some(())
}
