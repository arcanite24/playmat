//! Death Spark: "At the beginning of your upkeep, if Death Spark is in your graveyard with a
//! creature card directly above it, you may pay {1}. If you do, return Death Spark to your hand."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("DeathSpark.DeathSparkCondition", cond)];

fn cond(game: &Game, you: Seat, source: ObjId) -> bool {
    let gy = &game.player(you).graveyard;
    let Some(pos) = gy.iter().position(|&c| c == source) else {
        return false;
    };
    gy.get(pos + 1).is_some_and(|&c| game.has_type(c, CardType::Creature))
}
