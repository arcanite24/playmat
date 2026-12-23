//! Tetsuo, Imperial Champion: predicate matching an instant or sorcery card with mana value less
//! than or equal to the greatest mana value among Equipment attached to Tetsuo.

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("TetsuoImperialChampion.TetsuoImperialChampionPredicate", pred)];

fn pred(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let max_mv = game
        .battlefield
        .iter()
        .filter(|&&p| {
            game.attached(p) == Some(src) && game.has_subtype(p, "Equipment")
        })
        .map(|&p| game.obj(p).def.mana_value())
        .max()
        .unwrap_or(0);
    game.obj(id).def.mana_value() <= max_mv
}
