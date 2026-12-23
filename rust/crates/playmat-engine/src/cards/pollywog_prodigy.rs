//! Pollywog Prodigy: "Evolve. Whenever an opponent casts a noncreature spell with mana value less than Pollywog
//! Prodigy's power, draw a card."

use super::*;

pub const HANDLERS: &[Handler] = &[Handler::predicate("PollywogProdigy.PollywogProdigyPredicate", less_than_power)];

fn less_than_power(game: &Game, _you: Seat, source: Option<ObjId>, id: ObjId) -> bool {
    let Some(src) = source else { return false };
    let power = game.power_toughness(src).0;
    let x_count = game.obj(id).def.cost.x as i32;
    let stack_x = game
        .stack
        .iter()
        .rev()
        .find(|i| i.card == id && i.ability.is_none())
        .map_or(0, |i| i.x);
    let mv = game.obj(id).def.mana_value() as i32 + x_count * stack_x;
    mv < power
}
