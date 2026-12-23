//! Vengeful Firebrand: "Vengeful Firebrand has haste as long as a Warrior card is in your
//! graveyard."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::condition("VengefulFirebrand.VengefulFirebrandCondition", cond)];

fn cond(game: &Game, you: Seat, _source: ObjId) -> bool {
    game.player(you).graveyard.iter().any(|&c| game.has_subtype(c, "Warrior"))
}
