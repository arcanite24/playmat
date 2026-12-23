//! Guildsworn Prowler: "When Guildsworn Prowler dies, if it wasn't blocking, draw a card."

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("GuildswornProwler.GuildswornProwlerCondition", wasnt_blocking_or_blocked)];

/// Matches `BlockingOrBlockedWatcher.check(permanent, game)` negated, using the source's current zone change count
/// (or one less if it has already moved off the battlefield).
fn wasnt_blocking_or_blocked(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    let z = if o.zone == Zone::Battlefield {
        o.zcc
    } else {
        o.zcc.saturating_sub(1)
    };
    !game.watch.blocks.iter().any(|&((b, bz), (a, az))| (b == source && bz == z) || (a == source && az == z))
}
