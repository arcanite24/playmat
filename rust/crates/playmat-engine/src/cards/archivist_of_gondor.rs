//! Archivist of Gondor's condition checks whether the monarch is unclaimed.

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("ArchivistOfGondorCondition", no_monarch)];

fn no_monarch(game: &Game, _you: Seat, _source: ObjId) -> bool {
    game.monarch.is_none()
}
