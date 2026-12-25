//! Anya gets +3/+3 for each opponent below half their starting life total.

use super::*;

pub const HANDLERS: &[Handler] = &[
    Handler::value("AnyaMercilessAngelDynamicValue", low_life_opponents),
    Handler::condition("AnyaMercilessAngelCondition", any_low_life_opponent),
];

fn low_life_opponents(game: &Game, you: Seat, _source: ObjId, _x: i32) -> i32 {
    ((0..game.seats())
        .filter(|&opponent| {
            opponent != you && !game.is_ally(you, opponent) && game.player(opponent).life < game.starting_life / 2
        })
        .count() as i32)
        * 3
}

fn any_low_life_opponent(game: &Game, you: Seat, source: ObjId) -> bool {
    low_life_opponents(game, you, source, 0) > 0
}
