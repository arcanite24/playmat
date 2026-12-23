//! Permafrost Trap: "If an opponent had a green creature enter the battlefield under their control this turn, you may
//! pay {U} rather than pay Permafrost Trap's mana cost."

use super::*;
use crate::card::Color;

pub const HANDLERS: &[Handler] =
    &[Handler::condition("PermafrostTrap.PermafrostTrapCondition", opponent_green_creature_entered)];

fn opponent_green_creature_entered(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.watch.entered_permanents.iter().any(|&(o, _z, seat)| {
        seat != you && game.has_type(o, CardType::Creature) && game.colors(o).contains(&Color::G)
    })
}
