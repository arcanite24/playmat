//! Sidar Kondo of Jamuraa: "Flanking. Creatures your opponents control without flying or reach can't block creatures
//! with power 2 or less. Partner."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "SidarKondoOfJamuraa.SidarKondoOfJamuraaCantBlockCreaturesSourceEffect",
    applies,
    &[Restrict::CantBlock(cant_block)],
)
.args(&["filter"])];

/// Creatures your opponents control without flying or reach
fn applies(game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    cx.opponent(game.obj(id).controller)
        && !game.has_ability(id, &AbilityDef::FlyingAbility)
        && !game.has_ability(id, &AbilityDef::ReachAbility)
}

/// Can't block attackers matching the filter (power 2 or less)
fn cant_block(game: &Game, cx: &StaticCx, _blocker: ObjId, attacker: ObjId) -> bool {
    cx.matches(game, 0, attacker)
}
