//! Impact Resonance: "Impact Resonance deals X damage divided as you choose among any number of target creatures,
//! where X is the greatest amount of damage dealt by a source to a permanent or player this turn."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::value(
    "ImpactResonance.GreatestAmountOfDamageDealtValue",
    greatest_damage,
)];

fn greatest_damage(game: &Game, _you: Seat, _source: ObjId, _x: i32) -> i32 {
    game.watch.damage.iter().map(|d| d.amount).max().unwrap_or(0)
}
