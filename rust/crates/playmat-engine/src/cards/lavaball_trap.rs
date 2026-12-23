//! Lavaball Trap: "If an opponent had two or more lands enter the battlefield under their control this turn, you may
//! pay {3}{R}{R} rather than pay Lavaball Trap's mana cost. Destroy two target lands. Lavaball Trap deals 4 damage
//! to each creature."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("LavaballTrap.LavaballTrapCondition", opp_two_lands)];

fn opp_two_lands(game: &Game, you: Seat, _src: ObjId) -> bool {
    game.players
        .iter()
        .enumerate()
        .any(|(seat, p)| seat != you && p.lands_entered >= 2)
}
