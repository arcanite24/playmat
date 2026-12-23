//! Baloth Cage Trap: "If an opponent had an artifact enter the battlefield under their control this turn,
//! you may pay {1}{G} rather than pay this spell's mana cost. Create a 4/4 green Beast creature token."
//! (`BalothCageTrapCondition`)

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition(
    "BalothCageTrap.BalothCageTrapCondition",
    opponent_artifact_entered,
)];

fn opponent_artifact_entered(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.entered.iter().any(|&(seat, is_artifact, _, _)| seat != you && is_artifact)
}
