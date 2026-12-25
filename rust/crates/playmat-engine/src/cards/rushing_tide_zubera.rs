//! Rushing-Tide Zubera: "When Rushing-Tide Zubera dies, if 4 or more damage was dealt to it this turn, draw three
//! cards."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("RushingTideZubera.RushingTideZuberaCondition", check)];

fn check(game: &Game, _you: Seat, source: ObjId) -> bool {
    let o = game.obj(source);
    let zcc = if o.zone == Zone::Battlefield {
        o.zcc
    } else {
        // `state.rs` leaves `t.ability.1` at the graveyard zcc when `t.card == id` for `Trigger::Dies`,
        // while `game.watch.damage` recorded `d.to_zcc` on the battlefield.
        game.resolving_item
            .as_ref()
            .filter(|i| i.card == source)
            .and_then(|i| i.ability.map(|(_, z)| z.saturating_sub(1)))
            .unwrap_or_else(|| o.zcc.saturating_sub(1))
    };
    let total: i32 = game
        .watch
        .damage
        .iter()
        .filter(|d| d.to == Target::Obj(source) && d.to_zcc == zcc)
        .map(|d| d.amount)
        .sum();
    total >= 4
}
