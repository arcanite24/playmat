//! Archivist of Gondor: "When your commander deals combat damage to a player, if there is no monarch, you become
//! the monarch. At the beginning of the monarch's end step, that player draws a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("ArchivistOfGondor.ArchivistOfGondorCondition", no_monarch)];

fn no_monarch(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.monarch.is_none()
}
