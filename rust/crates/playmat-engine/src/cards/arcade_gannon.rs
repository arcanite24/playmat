//! Arcade Gannon: "For Auld Lang Syne -- Once during each of your turns, you may cast an artifact or Human spell
//! from your graveyard with mana value less than or equal to the number of quest counters on Arcade Gannon."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("ArcadeGannon.ArcadeGannonPredicate", mv_le_quest)];

fn mv_le_quest(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    game.obj(id).def.mana_value() as i32 <= game.obj(src).counter("quest")
}
