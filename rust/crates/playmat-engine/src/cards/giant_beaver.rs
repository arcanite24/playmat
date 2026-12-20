//! Giant Beaver: "Vigilance. Whenever Giant Beaver attacks while saddled, put a +1/+1 counter on target creature
//! that saddled it this turn. Saddle 3"

use super::*;

pub const HANDLERS: &[Handler] =
    &[Handler::predicate("SaddledSourceThisTurnPredicate", saddled_source_this_turn)];

/// True when `id` saddled `source` earlier this turn (`SaddledMountWatcher.saddleMap`, recorded by `SaddleCost` as
/// `"saddled mount <obj> <zcc> <turn>"` on each saddling creature).
fn saddled_source_this_turn(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(mount) = source else { return false };
    let zcc = game
        .resolving_item
        .as_ref()
        .filter(|r| r.card == mount)
        .and_then(|r| r.ability.map(|(_, z)| z))
        .unwrap_or_else(|| game.obj(mount).zcc);
    let mark = format!("saddled mount {} {} {}", mount.0, zcc, game.turn);
    game.obj(id).marks.contains(&mark)
}
