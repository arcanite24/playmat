//! Yosei, the Morning Star: "When Yosei, the Morning Star dies, target player skips their next untap step. Tap
//! up to five target permanents that player controls."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::target(
    "YoseiTheMorningStar.YoseiTheMorningStarTarget",
    "new TargetPermanent(0, 5, filterTemplate, false)",
    can_target,
)];

fn can_target(game: &Game, _you: Seat, _source: Option<ObjId>, id: ObjId) -> bool {
    let Some(Target::Player(p)) = game.chosen_before.first() else {
        return false;
    };
    let o = game.obj(id);
    o.zone == Zone::Battlefield && o.controller == *p
}
