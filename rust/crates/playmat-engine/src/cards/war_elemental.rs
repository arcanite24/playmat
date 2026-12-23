//! War Elemental: "When War Elemental enters the battlefield, sacrifice it unless an opponent was dealt damage this
//! turn. Whenever an opponent is dealt damage, put that many +1/+1 counters on War Elemental."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("WarElemental.WarElementalCondition", opp_dealt_damage)];

fn opp_dealt_damage(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.damaged_players.iter().any(|&(_, _, seat)| seat != you)
}
