//! Bloodcrazed Goblin: "Bloodcrazed Goblin can't attack unless an opponent has been dealt damage this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "BloodcrazedGoblin.BloodcrazedGoblinEffect",
    is_source,
    &[Restrict::CantAttack(no_opponent_damaged)],
)];

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn no_opponent_damaged(game: &Game, cx: &StaticCx, _attacker: ObjId) -> bool {
    !game.damaged_players.iter().any(|(_, _, p)| cx.opponent(*p))
}
