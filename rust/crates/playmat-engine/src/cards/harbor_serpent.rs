//! Harbor Serpent: "Islandwalk. Harbor Serpent can't attack unless there are five or more Islands on the battlefield."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::restriction(
    "HarborSerpent.HarborSerpentEffect",
    is_source,
    &[Restrict::CantAttack(fewer_than_five_islands)],
)];

fn is_source(_game: &Game, cx: &StaticCx, id: ObjId) -> bool {
    id == cx.source
}

fn fewer_than_five_islands(game: &Game, _cx: &StaticCx, _attacker: ObjId) -> bool {
    game.battlefield
        .iter()
        .filter(|&&id| game.has_type(id, CardType::Land) && game.has_subtype(id, "Island"))
        .count()
        < 5
}
