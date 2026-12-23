//! Cloud's Limit Break: "Blade Beam: Destroy any number of target tapped creatures with different controllers."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "CloudsLimitBreak.CloudsLimitBreakTarget",
    "new TargetPermanent(0, Integer.MAX_VALUE, filter1, false)",
    can_target,
)];

fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let ctrl = game.obj(id).controller;
    for t in &game.chosen_before {
        if let Target::Obj(other) = *t {
            if other != id && game.obj(other).zone == Zone::Battlefield && game.obj(other).controller == ctrl {
                return false;
            }
        }
    }
    true
}
