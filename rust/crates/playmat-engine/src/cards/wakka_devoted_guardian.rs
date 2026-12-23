//! Wakka, Devoted Guardian:
//! - "Whenever Wakka deals combat damage to a player, destroy up to one target artifact that player controls and
//!   put a +1/+1 counter on Wakka." (`WakkaDevotedGuardianPredicate`)
//! - "At the beginning of your end step, if a counter was put on Wakka this turn, put a +1/+1 counter on each
//!   other creature you control." (`WakkaDevotedGuardianCondition`)

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::predicate(
        "WakkaDevotedGuardian.WakkaDevotedGuardianPredicate",
        controlled_by_damaged_player,
    ),
    Handler::condition(
        "WakkaDevotedGuardian.WakkaDevotedGuardianCondition",
        counter_put_this_turn,
    ),
];

fn controlled_by_damaged_player(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let zcc = game.obj(src).zcc;
    let damaged_player = game
        .checking_item
        .as_ref()
        .or(game.resolving_item.as_ref())
        .filter(|i| i.card == src)
        .and_then(|i| {
            i.targets.first()?.first().and_then(|t| if let Target::Player(p) = *t { Some(p) } else { None })
        })
        .or_else(|| {
            game.watch.damage.iter().rev().find_map(|d| {
                if d.source == src && d.source_zcc == zcc && d.combat {
                    if let Target::Player(p) = d.to {
                        return Some(p);
                    }
                }
                None
            })
        });
    let Some(p) = damaged_player else { return false };
    game.obj(id).controller == p
}

fn counter_put_this_turn(game: &Game, _you: Seat, source: ObjId) -> bool {
    let zcc = game.obj(source).zcc;
    game.watch.counters_put.iter().any(|&(_, id, czcc, _, n, _)| id == source && czcc == zcc && n > 0)
}
