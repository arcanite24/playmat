//! Rory Williams: "The Last Centurion -- When you cast this spell from anywhere other than exile, exile it with
//! three time counters on it. It gains suspend. Then investigate."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::trigger(
    "RoryWilliams.RoryWilliamsTriggeredAbility",
    "new CastSourceTriggeredAbility($0, false)",
    not_from_exile,
)];

fn not_from_exile(game: &Game, item: &StackItem) -> bool {
    game.obj(item.card).cast_from != Some(Zone::Exile)
}
