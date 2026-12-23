//! Champion's Drake: "Flying. Champion's Drake gets +3/+3 as long as you control a creature with three or more level
//! counters on it."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ChampionsDrake.ChampionsDrakeCondition", cond)];

fn cond(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.battlefield.iter().copied().any(|id| {
        game.obj(id).controller == you
            && game.has_type(id, CardType::Creature)
            && game.obj(id).counter("level") >= 3
    })
}
